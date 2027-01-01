// SPDX-License-Identifier: MPL-2.0
use crate::{TelegramBotPlugin, files, types::ChatKey};
use astra_plugin_sdk::{PluginContext, ToolDef, ToolError};
use std::collections::BTreeMap;

// Each Telegram chat has one serial queue. A permit lives only for an
// authorised private message, and is dropped even on a failed or stopped turn.
#[derive(Default)]
pub struct Turns(std::sync::Mutex<BTreeMap<ChatKey, bool>>);
pub struct Permit<'a>(&'a Turns, ChatKey);
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().remove(&self.1);
    }
}
impl Turns {
    pub fn begin(&self, chat: ChatKey, guest: bool) -> Option<Permit<'_>> {
        if guest || chat.chat_id <= 0 {
            return None;
        }
        self.0.lock().unwrap().insert(chat, false);
        Some(Permit(self, chat))
    }
    pub fn active(&self, chat: ChatKey) -> bool {
        self.0.lock().unwrap().contains_key(&chat)
    }
    pub fn sent(&self, chat: ChatKey) -> bool {
        self.0.lock().unwrap().get(&chat) == Some(&true)
    }
    fn mark(&self, chat: ChatKey) {
        if let Some(done) = self.0.lock().unwrap().get_mut(&chat) {
            *done = true;
        }
    }
}

pub fn definitions() -> Vec<ToolDef> {
    vec![
        ToolDef::new("telegram_chat_status","Проверь, связан ли диалог с личным чатом Telegram."),
        ToolDef::new("telegram_send_file","По просьбе пользователя отправь файл из ~/Изображения/Astra или ~/Документы/Astra-Telegram в связанный личный чат. При успехе не выводи TG_FILE.")
        .with_schema(r#"{"type":"object","properties":{"filename":{"type":"string","description":"Имя файла без пути"},"original":{"type":"boolean","description":"Отправить оригинал как документ"}},"required":["filename"],"additionalProperties":false}"#)
    ]
}
fn route(map: &BTreeMap<String, String>, id: &str, owner: &str, turns: &Turns) -> Option<ChatKey> {
    if id.is_empty() {
        return None;
    }
    let mut keys = map.iter().filter(|(_, v)| v.as_str() == id);
    let chat: ChatKey = keys.next()?.0.parse().ok()?;
    if keys.next().is_some()
        || chat.chat_id <= 0
        || chat
            .thread_id
            .is_some_and(|t| t <= 0 || t > i32::MAX as i64)
    {
        return None;
    }
    if turns.active(chat) {
        return Some(chat);
    }
    owner
        .split(',')
        .any(|v| v.trim().parse::<i64>().ok() == Some(chat.chat_id))
        .then_some(chat)
}

impl TelegramBotPlugin {
    pub async fn dispatch(
        &self,
        ctx: &PluginContext,
        name: &str,
        args: &str,
    ) -> Result<String, ToolError> {
        let id = ctx
            .invocation()
            .and_then(|i| i.conversation())
            .unwrap_or_default();
        let cfg = self.config.read().await.clone();
        if !cfg.allow_files {
            return Err(ToolError::Unauthorized(
                "Enable photos and documents in Telegram Bot settings first.".into(),
            ));
        }
        let owner = cfg.allowed_usernames;
        let api = self.telegram.lock().await.clone();
        let state = self.state.read().await;
        let chat = api
            .as_ref()
            .and_then(|tg| route(&state.conversations, id, &owner, &tg.turns));
        drop(state);
        match name {
            "telegram_chat_status" => Ok(if chat.is_some() {
                "Диалог связан с личным чатом Telegram."
            } else {
                "Связь с личным чатом не подтверждена."
            }
            .into()),
            "telegram_send_file" => {
                let chat = chat.ok_or_else(|| {
                    ToolError::Unauthorized("Нет однозначной привязки к личному чату.".into())
                })?;
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Upload {
                    filename: String,
                    #[serde(default)]
                    original: bool,
                }
                let a: Upload = serde_json::from_str(args)?;
                let api = api.ok_or_else(|| ToolError::Internal("Бот отключён.".into()))?;
                if api.turns.sent(chat) {
                    return Ok("Вложение уже отправлено в этом ответе.".into());
                }
                files::upload(&api, chat, &a.filename, a.original)
                    .await
                    .map_err(|e| ToolError::Internal(self.i18n.t(e)))?;
                api.turns.mark(chat);
                Ok("Telegram принял вложение.".into())
            }
            _ => Err(ToolError::NotFound(name.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permit_scope() {
        let turns = Turns::default();
        let map = BTreeMap::from([("123".to_string(), "c".to_string())]);
        let key = ChatKey::new(123, None);
        assert!(turns.begin(key, true).is_none());
        assert!(turns.begin(ChatKey::new(-123, None), false).is_none());
        let guard = turns.begin(key, false).unwrap();
        assert_eq!(route(&map, "c", "@name", &turns), Some(key));
        turns.mark(key);
        assert!(turns.sent(key));
        drop(guard);
        assert_eq!(route(&map, "c", "@name", &turns), None);
    }
    #[test]
    fn own_route() {
        let mut map = BTreeMap::from([
            ("123:52".into(), "topic".into()),
            ("-123".into(), "group".into()),
        ]);
        assert_eq!(
            route(&map, "topic", "123", &Turns::default()),
            Some(ChatKey::new(123, Some(52)))
        );
        assert!(route(&map, "group", "123", &Turns::default()).is_none());
        assert!(route(&map, "topic", "321", &Turns::default()).is_none());
        map.insert("123".into(), "topic".into());
        assert!(route(&map, "topic", "123", &Turns::default()).is_none());
    }
    #[tokio::test]
    async fn wire_tools() -> anyhow::Result<()> {
        let w = astra_plugin_sdk::testing::WireHarness::start(TelegramBotPlugin::default()).await?;
        assert_eq!(w.list_tools().await?.len(), 2);
        assert!(!w.call_tool("telegram_chat_status", "{}").await?.success);
        assert!(
            !w.call_tool("telegram_send_file", r#"{"filename":"example.png"}"#)
                .await?
                .success
        );
        w.shutdown().await?;
        Ok(())
    }
}
