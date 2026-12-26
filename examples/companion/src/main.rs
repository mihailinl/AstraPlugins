use astra_plugin_sdk::prelude::*;

struct CompanionCat {
    i18n: I18n,
}

impl Default for CompanionCat {
    fn default() -> Self {
        // `discover()` rather than `load("locales")`: it honours
        // $ASTRA_PLUGIN_DIR when the daemon sets it, and falls back to the
        // working directory, which is the only reason the old form worked.
        Self { i18n: I18n::discover() }
    }
}

#[async_trait]
impl PluginCapability for CompanionCat {
    /// The cat has no settings — that is the whole of `NoConfig`.
    type Config = NoConfig;

    async fn ui_contributions(&self) -> Vec<UiContribution> {
        vec![UiContribution::overlay("cat-overlay", "cat.js")]
    }

    async fn on_language_changed(&self, _ctx: &PluginContext, language: &str) {
        self.i18n.set_language(language);
    }

    async fn handle_ui_call(
        &self,
        _ctx: &PluginContext,
        method: &str,
        _params_json: &str,
    ) -> Result<String, ToolError> {
        // Two piles of lines, told apart by prefix: what the cat says on its own,
        // and what it says while carrying a piece of the window off.
        match method {
            "getRandomMessage" => Ok(self.random_line("msg.")),
            "getMischiefMessage" => Ok(self.random_line("mischief.")),
            _ => Err(ToolError::NotFound(format!("Unknown method: {method}"))),
        }
    }
}

impl CompanionCat {
    /// One of the `<prefix>N` keys, as `{"message": …}` in the current language.
    fn random_line(&self, prefix: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos() as usize;
        // This used to be `nanos % 41`, under a comment saying it must
        // match the number of `msg.N` keys in the locale files. Nothing
        // made it match. Adding a 42nd line to en.json and ru.json would
        // have left the cat silently unable to say it, and deleting one
        // would have had `t()` return the bare key `msg.41` to a user.
        //
        // `count_prefixed` counts across the UNION of every locale
        // loaded, so a language somebody has not finished translating
        // cannot change the modulus and make two users see different
        // numbers of messages.
        let n = self.i18n.count_prefixed(prefix);
        if n == 0 {
            // No such key loaded at all. `discover()` never fails, it
            // just finds nothing, and `nanos % 0` panics — so this says
            // which of the two happened instead of taking the process
            // down inside a UI call.
            let why = if self.i18n.load_errors().is_empty() {
                format!(
                    "no {prefix}* keys in {:?}",
                    self.i18n.source_dir().unwrap_or(std::path::Path::new("locales"))
                )
            } else {
                self.i18n.load_errors().join("; ")
            };
            return serde_json::json!({ "message": "", "error": why }).to_string();
        }
        let key = format!("{prefix}{}", nanos % n);
        serde_json::json!({ "message": self.i18n.t(&key) }).to_string()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    astra_plugin_sdk::run(CompanionCat::default()).await
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use astra_plugin_sdk::testing::Harness;

    use super::*;

    /// Every line a method can answer in `language`. The pick is by the clock,
    /// so ask until no new one has turned up for a long while.
    async fn said(method: &str, language: &str) -> HashSet<String> {
        let h = Harness::new(CompanionCat::default()).start().await.unwrap();
        h.language_changed(language).await;
        let mut lines = HashSet::new();
        let mut quiet = 0;
        while quiet < 2000 {
            let answer = h.ui_call(method, serde_json::json!({})).await.unwrap();
            let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
            quiet += 1;
            if lines.insert(answer["message"].as_str().unwrap().to_string()) {
                quiet = 0;
            }
        }
        lines
    }

    #[tokio::test]
    async fn what_the_cat_says_while_carrying_is_translated_and_kept_apart() {
        for (language, carrying, ordinary) in [("en", "Mine now!", "Meow!"), ("ru", "Теперь это моё!", "Мяу!")] {
            let mischief = said("getMischiefMessage", language).await;
            assert_eq!(mischief.len(), 8, "{mischief:?}");
            assert!(mischief.contains(carrying), "{mischief:?}");

            let lines = said("getRandomMessage", language).await;
            assert!(lines.contains(ordinary), "{lines:?}");
            assert!(lines.is_disjoint(&mischief), "{lines:?}");
        }
    }

    #[test]
    fn the_page_asks_for_those_lines_and_holds_none_of_its_own() {
        let page = include_str!("../ui/cat.js");
        assert!(page.contains("\"getMischiefMessage\""));
        assert!(!page.contains("Mine now!"));
    }
}
