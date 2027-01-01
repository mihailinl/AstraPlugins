// SPDX-License-Identifier: MPL-2.0
//! Telegram-only controls. No model-supplied commands, paths or arguments.
use crate::{
    telegram::TelegramApi,
    types::{BotConfig, ChatKey},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    process::Stdio,
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, sync::oneshot};

type Key = (ChatKey, i32);
#[derive(Default)]
pub struct Buttons(Mutex<HashMap<Key, oneshot::Sender<String>>>);

impl Buttons {
    pub(crate) fn take(&self, v: &Value) -> bool {
        let Some(user) = v["from"]["id"].as_i64() else {
            return false;
        };
        let m = &v["message"];
        if user <= 0 || m["chat"]["id"] != user || m["chat"]["type"] != "private" {
            return false;
        }
        let Some(id) = m["message_id"].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            return false;
        };
        let Some(choice) = v["data"].as_str() else {
            return false;
        };
        let key = (ChatKey::new(user, m["message_thread_id"].as_i64()), id);
        self.0
            .lock()
            .unwrap()
            .remove(&key)
            .is_some_and(|tx| tx.send(choice.to_string()).is_ok())
    }
}

impl TelegramApi {
    async fn button_call(&self, method: &str, body: Value) -> Option<Value> {
        let v: Value = self
            .http
            .post(format!("{}/{method}", self.api_url))
            .json(&body)
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        (v["ok"] == true).then(|| v["result"].clone())
    }
    pub async fn callback(&self, v: Value) {
        let ok = self.buttons.take(&v);
        self.button_call(
            "answerCallbackQuery",
            json!({"callback_query_id":v["id"],"text":if ok{"Принято"}else{"Кнопка устарела"}}),
        )
        .await;
    }
    pub async fn ask(&self, chat: ChatKey, text: &str, choices: &[(&str, &str)]) -> Option<String> {
        if chat.chat_id <= 0 {
            return None;
        }
        let rows: Vec<_> = choices
            .chunks(2)
            .map(|row| {
                row.iter()
                    .map(|(label, key)| json!({"text":label,"callback_data":key}))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut body =
            json!({"chat_id":chat.chat_id,"text":text,"reply_markup":{"inline_keyboard":rows}});
        if let Some(t) = chat.thread() {
            body["message_thread_id"] = t.into()
        }
        let result = self.button_call("sendMessage", body).await?;
        let id = i32::try_from(result["message_id"].as_i64()?).ok()?;
        let key = (chat, id);
        let (tx, rx) = oneshot::channel();
        self.buttons.0.lock().unwrap().insert(key, tx);
        let answer = tokio::time::timeout(Duration::from_secs(90), rx)
            .await
            .ok()
            .and_then(Result::ok)
            .filter(|s| choices.iter().any(|(_, v)| v == s));
        self.buttons.0.lock().unwrap().remove(&key);
        self.button_call(
            "editMessageReplyMarkup",
            json!({"chat_id":chat.chat_id,"message_id":id,"reply_markup":{"inline_keyboard":[]}}),
        )
        .await;
        answer
    }
    pub async fn confirm(&self, chat: ChatKey, text: &str) -> bool {
        let ok = self
            .ask(chat, text, &[("Да", "yes"), ("Нет", "no")])
            .await
            .as_deref()
            == Some("yes");
        if !ok {
            let _ = self.send(chat, "Отменено.").await;
        }
        ok
    }
}

pub fn risky(text: &str) -> bool {
    let s = text.to_lowercase();
    [
        "удал",
        "снеси",
        "сотри",
        "стереть",
        "очист",
        "перезапи",
        "замени",
        "запуш",
        "пушни",
        "push",
        "delete",
        "overwrite",
        "remove ",
        "rm ",
        "reset --hard",
        "clean -f",
        "truncate ",
        "drop table",
    ]
    .iter()
    .any(|word| s.contains(word))
}

pub fn owner(cfg: &BotConfig, chat: ChatKey) -> bool {
    chat.chat_id > 0 && cfg.dev_user_id.trim().parse::<i64>() == Ok(chat.chat_id)
}

pub const MENU: &[(&str, &str)] = &[
    ("Запустить тесты", "tests"),
    ("Сборка", "build"),
    ("Показать diff", "diff"),
    ("Скриншот", "screenshot"),
    ("Закрыть", "cancel"),
];

pub fn command(action: &str) -> Option<(&'static str, &'static [&'static str])> {
    match action {
        "tests" => Some(("/usr/bin/cargo", &["test", "--locked", "--offline"])),
        "build" => Some(("/usr/bin/cargo", &["build", "--locked", "--offline"])),
        "diff" => Some((
            "/usr/bin/git",
            &[
                "--no-pager",
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "HEAD",
                "--",
            ],
        )),
        _ => None,
    }
}

pub async fn document(api: &TelegramApi, chat: ChatKey, name: &str, bytes: &[u8]) -> bool {
    let Ok(tmp) = tempfile::tempdir() else {
        return false;
    };
    let path = tmp.path().join(name);
    tokio::fs::write(&path, bytes).await.is_ok() && api.send_document(chat, &path).await.is_ok()
}

const LIMIT: usize = 4_000_000;
async fn drain(mut stream: impl tokio::io::AsyncRead + Unpin) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    (&mut stream)
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut buf)
        .await?;
    tokio::io::copy(&mut stream, &mut tokio::io::sink()).await?;
    Ok(buf)
}
async fn execute(action: &str, dir: &Path) -> anyhow::Result<(bool, Vec<u8>, Vec<u8>)> {
    let (program, args) = command(action).ok_or_else(|| anyhow::anyhow!("unknown command"))?;
    anyhow::ensure!(dir.is_absolute() && dir.is_dir());
    let mut cmd = tokio::process::Command::new("/usr/bin/timeout");
    cmd.args(["--kill-after=5s", "900s", program]);
    cmd.args(args)
        .current_dir(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("CARGO_TERM_COLOR", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for key in ["HOME", "LANG", "RUSTUP_HOME", "CARGO_HOME"] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let (status, out, err) = tokio::time::timeout(Duration::from_secs(920), async {
        tokio::try_join!(child.wait(), drain(stdout), drain(stderr))
    })
    .await??;
    if status.code() == Some(124) {
        anyhow::bail!("timeout")
    }
    Ok((status.success(), out, err))
}

fn tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().rev().take(6).collect::<Vec<_>>();
    lines.reverse();
    let s = lines.join("\n");
    s.chars()
        .skip(s.chars().count().saturating_sub(900))
        .collect()
}

pub async fn run(api: &TelegramApi, chat: ChatKey, action: &str, dir: &Path) {
    let start = Instant::now();
    let _ = api.send(chat, &format!("Запущено · {action}")).await;
    let Ok((ok, mut out, err)) = execute(action, dir).await else {
        let _ = api
            .send(
                chat,
                "Задача прервана. Проверь путь и инструменты проекта. Лимит — 15 минут.",
            )
            .await;
        return;
    };
    let mut summary = format!(
        "{} · {action} · {} с",
        if ok { "Готово" } else { "Ошибка" },
        start.elapsed().as_secs()
    );
    if !ok {
        summary.push('\n');
        if !out.is_empty() {
            summary.push_str(&tail(&out));
            summary.push('\n');
        }
        summary.push_str(&tail(&err));
    }
    let diff = action == "diff" && ok;
    if !diff && !err.is_empty() {
        out.extend_from_slice(b"\n--- stderr ---\n");
        out.extend_from_slice(&err);
    }
    if out.len() > LIMIT {
        summary.push_str("\nФайл превышает 4 МБ и не отправлен.");
    } else if out.is_empty() {
        summary.push_str(if diff {
            "\nНет изменений отслеживаемых файлов."
        } else {
            "\nНет вывода."
        });
    } else if !document(
        api,
        chat,
        if diff { "changes.diff" } else { "task.log" },
        &out,
    )
    .await
    {
        summary.push_str("\nФайл не доставлен.");
    }
    let _ = api.send(chat, &summary).await;
}

pub fn attachment(answer: &str) -> Option<&'static str> {
    if answer.contains("diff --git ") || answer.contains("```diff") {
        Some("answer.diff")
    } else if answer.chars().count() > 1800
        || answer.lines().count() > 28
        || answer.contains("```log")
    {
        Some("answer.txt")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "requires local Git, Cargo and GNU timeout"]
    async fn local_jobs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("/usr/bin/git")
                    .current_dir(dir)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            )
        };
        git(&["init", "-q"]);
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname='fixture'\nversion='0.1.0'\nedition='2021'\n[lib]\npath='lib.rs'\n",
        )
        .unwrap();
        std::fs::write(dir.join("lib.rs"), "").unwrap();
        std::fs::write(
            dir.join("Cargo.lock"),
            "version = 4\n[[package]]\nname='fixture'\nversion='0.1.0'\n",
        )
        .unwrap();
        git(&["add", "lib.rs"]);
        git(&[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "fixture",
        ]);
        std::fs::write(
            dir.join("lib.rs"),
            "#[test] fn fail(){panic!(\"fixture failure\")}",
        )
        .unwrap();
        assert!(execute("build", dir).await.unwrap().0);
        let (ok, out, _) = execute("tests", dir).await.unwrap();
        assert!(!ok && String::from_utf8_lossy(&out).contains("fixture failure"));
        let (ok, out, _) = execute("diff", dir).await.unwrap();
        assert!(ok && String::from_utf8_lossy(&out).contains("diff --git"));
    }
    #[test]
    fn guards() {
        for s in ["удали файл", "Перезапиши", "git push origin main"] {
            assert!(risky(s));
        }
        assert!(!risky("покажи изменения"));
        assert!(command("tests; rm -rf").is_none());
        assert!(command("diff --stat").is_none());
        assert!(attachment("hello").is_none());
        assert_eq!(attachment(&"abc".repeat(900)), Some("answer.txt"));
        assert_eq!(attachment("diff --git a b"), Some("answer.diff"));
    }
    #[tokio::test]
    async fn scoped_once() {
        let buttons = Buttons::default();
        let (tx, rx) = oneshot::channel();
        buttons
            .0
            .lock()
            .unwrap()
            .insert((ChatKey::new(9, Some(3)), 12), tx);
        let mut v = json!({"from":{"id":8},"message":{"chat":{"type":"private","id":9},"message_id":12,"message_thread_id":3},"data":"yes"});
        assert!(!buttons.take(&v));
        v["from"]["id"] = json!(9);
        v["message"]["message_thread_id"] = json!(4);
        assert!(!buttons.take(&v));
        v["message"]["message_thread_id"] = json!(3);
        assert!(buttons.take(&v));
        assert!(!buttons.take(&v));
        assert_eq!(rx.await.unwrap(), "yes");
    }
}
