// SPDX-License-Identifier: MPL-2.0
use crate::{telegram::TelegramApi, types::ChatKey};
use std::{fs, io::Read, path::Path};

pub fn enabled(chat: ChatKey, guest: bool, text: &str) -> bool {
    !guest
        && chat.chat_id > 0
        && [
            "улучш",
            "обработ",
            "редактир",
            "измени",
            "передел",
            "скин",
            "скид",
            "кинь",
            "пошл",
            "вылож",
            "присл",
            "высл",
            "загрузи",
            "прикреп",
            "пришл",
            "отошл",
            "отправ",
            "перешл",
            "покаж",
            "сброс",
            "вышл",
            "сгенер",
            "нарис",
            "send",
            "attach",
            "generate",
            "draw",
        ]
        .iter()
        .any(|w| {
            text.to_lowercase()
                .split(|c: char| !c.is_alphabetic())
                .any(|s| s.starts_with(w))
        })
}

pub fn prompt(text: &str, enabled: bool) -> String {
    let instructions = if enabled {
        "Если просят прислать файл, показать, улучшить или создать картинку, вызови telegram_send_file. Если нет привязки или инструмент недоступен, верни ТОЛЬКО одну строку TG_FILE:имя_файла. Не используй оба способа сразу. Расположи файл прямо в ~/Изображения/Astra или ~/Документы/Astra-Telegram. Для «скинь её сюда» найди точное имя ранее созданной картинки. Подтверждай отправку только после успеха инструмента."
    } else {
        "Не подтверждай отправку файла без подтверждения Telegram."
    };
    format!(
        "[Источник сообщения: Telegram. «Сюда» означает текущий чат Telegram. Astra Connect не нужен. {instructions}]\n{text}"
    )
}

pub fn marker(answer: &str) -> Option<&str> {
    let s = answer.trim().strip_prefix("TG_FILE:")?.trim();
    (!s.is_empty() && !s.contains(['\n', '\r'])).then_some(s)
}

fn snapshot(home: &Path, name: &str) -> anyhow::Result<(tempfile::TempDir, bool)> {
    anyhow::ensure!(
        !name.is_empty()
            && !name.contains(':')
            && !name.starts_with('.')
            && !name.contains(['/', '\\'])
            && !name.chars().any(char::is_control)
    );
    let tmp = tempfile::tempdir()?;
    for dir in [
        "Изображения/Astra",
        "Документы/Astra-Telegram",
        "Pictures/Astra",
        "Documents/Astra-Telegram",
    ] {
        let root = home.join(dir);
        if root
            .strip_prefix(home)?
            .ancestors()
            .any(|a| home.join(a).is_symlink())
            || !root.is_dir()
        {
            continue;
        }
        let path = root.join(name);
        if !path.exists() {
            continue;
        }
        anyhow::ensure!(path.symlink_metadata()?.is_file());
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let file = options.read(true).open(path)?;
        let meta = file.metadata()?;
        const LIMIT: u64 = 48_000_000;
        anyhow::ensure!(meta.is_file() && (1..=LIMIT).contains(&meta.len()));
        let mut out = fs::File::create(tmp.path().join(name))?;
        let n = std::io::copy(&mut file.take(LIMIT + 1), &mut out)?;
        anyhow::ensure!(n == meta.len());
        let photo = n < 10_000_000
            && matches!(
                Path::new(name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "jpg" | "jpeg" | "png"
            );
        return Ok((tmp, photo));
    }
    anyhow::bail!("missing")
}

pub async fn send(
    api: &TelegramApi,
    i18n: &crate::types::SharedI18n,
    chat: ChatKey,
    name: &str,
    document: bool,
) {
    if let Err(message) = upload(api, chat, name, document).await {
        let _ = api.send(chat, &i18n.t(message)).await;
    }
}
pub async fn upload(
    api: &TelegramApi,
    chat: ChatKey,
    name: &str,
    document: bool,
) -> Result<(), &'static str> {
    let filename = name.to_owned();
    let result = tokio::task::spawn_blocking(move || {
        snapshot(
            &crate::inbox::home().ok_or_else(|| anyhow::anyhow!("no home directory"))?,
            &filename,
        )
    })
    .await;
    let Ok(Ok((tmp, photo))) = result else {
        return Err("bot.file_missing");
    };
    let path = tmp.path().join(name);
    let ok = if photo && !document {
        api.send_photo(chat, &path, "").await.is_ok()
    } else {
        api.send_document(chat, &path).await.is_ok()
    };
    if !ok {
        return Err("bot.file_unconfirmed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gate() {
        assert!(enabled(ChatKey::new(1, None), false, "Скинь её сюда"));
        assert!(!enabled(ChatKey::new(-1, None), false, "скинь"));
        assert!(!enabled(ChatKey::new(1, None), true, "скинь"));
        assert_eq!(marker("TG_FILE:a.png"), Some("a.png"));
        assert_eq!(marker("TG_FILE:a.png\nTG_FILE:b"), None);
    }
    #[test]
    fn paths() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("Изображения/Astra");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.png"), b"abc").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("a.png"), dir.join("link")).unwrap();
        assert!(snapshot(home.path(), "a.png").unwrap().1);
        for bad in ["../a.png", "link", ".env", "/etc/passwd", "missing"] {
            assert!(snapshot(home.path(), bad).is_err());
        }
    }
}
