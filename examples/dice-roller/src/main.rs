//! Dice Roller — the reference plugin for the macro layer.
//!
//! Everything here is written the way §3.1 of the production plan says a plugin
//! should be written: one dependency, `#[astra::plugin]`, `#[tool]`, and tool
//! schemas derived from the argument types rather than typed out by hand next
//! to a handler that may or may not still agree with them.
//!
//! The two impl blocks are deliberate. The plain one holds helpers — they are
//! ordinary methods and the macro never sees them. The annotated one holds what
//! Astra can call, and `#[hook]` inside it is the escape hatch: `action_types`
//! and `trigger_types` describe `FieldDef` rows with placeholders, defaults and
//! visibility conditions, which no `#[derive]` can invent from a Rust type, so
//! they are written out and moved into the trait impl verbatim.

use std::sync::atomic::{AtomicU64, Ordering};

use astra_plugin_sdk::prelude::*;

/// What the user sets in Astra → Plugins → Dice Roller.
///
/// `PluginConfig` is what makes `plugin.toml`'s `[config] schema` derivable
/// instead of hand-maintained; `Default` is required because the first payload
/// a freshly installed plugin receives is `{}`.
#[astra::args]
#[derive(PluginConfig)]
#[serde(default)]
pub struct DiceConfig {
    /// Sides per die when a roll does not say.
    default_sides: u32,
}

impl Default for DiceConfig {
    fn default() -> Self {
        Self { default_sides: 6 }
    }
}

/// `roll_dice` arguments. The doc comments below become the schema's field
/// descriptions, so the model is told what `sides` means in one place.
#[astra::args]
pub struct RollArgs {
    /// How many dice to roll (1-100).
    #[serde(default = "one")]
    count: u32,
    /// Sides per die. Omitted means "whatever the user configured".
    sides: Option<u32>,
    /// Added to the total once: 2 for "3d6+2", -1 for "3d6-1". Omitted means 0.
    #[serde(default)]
    modifier: i64,
}

/// `coin_flip` arguments.
#[astra::args]
pub struct FlipArgs {
    /// How many coins to flip (1-100).
    #[serde(default = "one")]
    count: u32,
}

fn one() -> u32 {
    1
}

#[derive(Default)]
pub struct DiceRoller {
    config: Config<DiceConfig>,
    total_rolls: AtomicU64,
    /// The last conversation this plugin was told about.
    ///
    /// Keeping it is explicitly allowed — an invocation's conversation id is
    /// stable and may be stored across restarts. This one lives only in memory
    /// because a dice roller has nothing to say hours later; a plugin that did
    /// would write it beside its own state.
    last_conversation: std::sync::Mutex<Option<String>>,
}

/// The most a `+K` or `-K` may add.
const MAX_MODIFIER: u32 = 1_000_000;

/// `+2` or `-1` as a roll shows it, and nothing when there is no modifier.
fn signed(modifier: i64) -> String {
    match modifier {
        0 => String::new(),
        m => format!("{m:+}"),
    }
}

/// A roll as the command editor writes it: `3d6+2`.
struct Notation {
    count: u32,
    sides: u32,
    modifier: i64,
}

// ── helpers: an ordinary inherent impl the macro never looks at ──────────────

impl DiceRoller {
    fn default_sides(&self) -> u32 {
        self.config.load().default_sides
    }

    fn roll(&self, count: u32, sides: u32) -> Vec<u32> {
        use std::time::SystemTime;
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();

        let mut results = Vec::with_capacity(count as usize);
        let mut state = seed.wrapping_add(self.total_rolls.load(Ordering::Relaxed) as u32);
        for _ in 0..count {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            results.push((state % sides) + 1);
        }
        self.total_rolls.fetch_add(count as u64, Ordering::Relaxed);
        results
    }

    /// `NdS`, `dS`, and either one with `+K` or `-K`; a capital D, spaces around
    /// the parts and a typographic minus are fine. Anything else is refused: a
    /// command that rolled some other dice than it was written for would look
    /// like it worked.
    fn parse_notation(&self, notation: &str) -> Result<Notation, ActionError> {
        let refused = || {
            ActionError::BadArguments(format!(
                "{notation:?} is not dice notation; write it like 3d6, d20 or 2d8+1"
            ))
        };
        // Two numbers with only a space between them are not one number: "1 2d6"
        // must not roll twelve dice.
        let words: Vec<&str> = notation.split_whitespace().collect();
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        if words.windows(2).any(|w| digit(w[0].chars().last()) && digit(w[1].chars().next())) {
            return Err(refused());
        }
        let text = words.concat().to_lowercase().replace(['\u{2212}', '\u{2013}'], "-");
        // Digits only: `str::parse` would also take a leading `+`. A number too
        // long for `u32` is still a number, and the clamp below answers it.
        let number = |digits: &str| {
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return Err(refused());
            }
            Ok(digits.parse().unwrap_or(u32::MAX))
        };

        let (count, rest) = text.split_once('d').ok_or_else(refused)?;
        let (sides, modifier) = match rest.find(['+', '-']) {
            Some(at) => (&rest[..at], Some(&rest[at..])),
            None => (rest, None),
        };
        let count = if count.is_empty() { 1 } else { number(count)? };
        let modifier = match modifier {
            Some(signed) => {
                let size = number(&signed[1..])?;
                if size > MAX_MODIFIER {
                    return Err(ActionError::BadArguments(format!(
                        "the number added in {notation:?} is too large; the most is {MAX_MODIFIER}, as in 3d6+{MAX_MODIFIER}"
                    )));
                }
                if signed.starts_with('-') { -i64::from(size) } else { i64::from(size) }
            }
            None => 0,
        };
        Ok(Notation {
            count: count.clamp(1, 100),
            sides: number(sides)?.clamp(2, 1000),
            modifier,
        })
    }

    /// Fire `on_roll_value` for each die, without blocking the caller. One `Arc`
    /// clone off the handler's context — this used to be a
    /// `Mutex<Option<Arc<Mutex<HostClient>>>>` and a `try_lock` that, when it
    /// lost, logged "host client not available yet" and fired nothing.
    fn fire_roll_values(&self, ctx: &PluginContext, results: &[u32], sides: u32, sum: i64) {
        let host = ctx.host().clone();
        let results = results.to_vec();
        tokio::spawn(async move {
            for v in results {
                let payload = json!({
                    "value": v.to_string(),
                    "roll": format!("1d{sides}"),
                    "sum": sum.to_string(),
                });
                if let Err(e) = host
                    .fire_trigger("on_roll_value", &payload.to_string())
                    .await
                {
                    let _ = host
                        .log_warn(&format!("failed to fire on_roll_value: {e}"))
                        .await;
                }
            }
        });
    }
}

// ── what Astra can call ──────────────────────────────────────────────────────

#[astra::plugin]
impl DiceRoller {
    /// Roll dice. Specify count, sides and modifier (e.g. 3d6+2 is 3, 6 and 2).
    #[tool]
    async fn roll_dice(&self, ctx: &PluginContext, a: RollArgs) -> Result<String, ToolError> {
        let sides = a.sides.unwrap_or_else(|| self.default_sides());
        if sides < 2 {
            return Err(ToolError::BadArguments("sides must be >= 2".into()));
        }
        if a.modifier.unsigned_abs() > u64::from(MAX_MODIFIER) {
            return Err(ToolError::BadArguments(format!(
                "modifier must be between -{MAX_MODIFIER} and {MAX_MODIFIER}"
            )));
        }
        let (count, sides) = (a.count.clamp(1, 100), sides.min(1000));
        let results = self.roll(count, sides);
        let sum = i64::from(results.iter().sum::<u32>()) + a.modifier;
        self.fire_roll_values(ctx, &results, sides, sum);
        let added = signed(a.modifier);
        Ok(format!("Rolled {count}d{sides}{added}: {results:?}{added} = {sum}"))
    }

    /// Roll dice and announce the result in the conversation that asked.
    ///
    /// The reference use of `ctx.invocation()`, and it is written the only way
    /// that works.
    ///
    /// **The send is detached, and that is not a style choice.** The
    /// conversation that invoked this tool is still running the turn waiting
    /// for this function to return. A chat message declares an intent for the
    /// *next* turn, so it queues behind the one that cannot finish until we
    /// answer. Awaiting the send here waits for a turn that is waiting for us,
    /// and the tool call times out. `tokio::spawn`, then return.
    #[tool]
    async fn roll_and_announce(&self, ctx: &PluginContext, a: RollArgs) -> Result<String, ToolError> {
        let sides = a.sides.unwrap_or_else(|| self.default_sides()).max(2).min(1000);
        let count = a.count.clamp(1, 100);
        let most = i64::from(MAX_MODIFIER);
        let modifier = a.modifier.clamp(-most, most);
        let results = self.roll(count, sides);
        let sum = i64::from(results.iter().sum::<u32>()) + modifier;
        let added = signed(modifier);
        let line = format!("You rolled {count}d{sides}{added}: {results:?}{added} = {sum}");

        // `None` is the ordinary answer, not an error: a trigger, a timer, this
        // plugin's own UI, a nested agent, or a daemon older than the field all
        // arrive here identically. The right response to all of them is to say
        // nothing rather than guess a conversation.
        let Some(conversation) = ctx.invocation().and_then(|i| i.conversation()).map(str::to_string)
        else {
            return Ok(format!("{line} (nobody to tell — not called from a conversation)"));
        };

        *self.last_conversation.lock().unwrap() = Some(conversation.clone());

        let host = ctx.host().clone();
        let announced = line.clone();
        tokio::spawn(async move {
            // The stream is not drained here on purpose. A send into a deleted
            // conversation is refused BEFORE any chunk — `NOT_FOUND` whose
            // message begins `conversation_gone:` — which is the case a stored
            // id actually produces, and it is visible in this `Result`. The
            // other half of the contract, a message that was accepted and then
            // outlived its chat in the queue, arrives as an error chunk inside
            // the stream; reading it needs a `Stream` extension trait, and this
            // example holds itself to one dependency (see `Cargo.toml`).
            match host.send_chat_message(&line, &conversation, false).await {
                Ok(_stream) => {}
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("conversation_gone:") {
                        // Deleted while we held the id. Forget it — do not
                        // retry, and do not fall back to another conversation.
                        let _ = host.log_info("the conversation is gone; dropping the id").await;
                    } else {
                        let _ = host.log_warn(&format!("could not announce the roll: {msg}")).await;
                    }
                }
            }
        });

        Ok(format!("{announced} — announced in the conversation that asked"))
    }

    /// Flip one or more coins.
    #[tool]
    async fn coin_flip(&self, a: FlipArgs) -> Result<String, ToolError> {
        let count = a.count.clamp(1, 100);
        let labels: Vec<&str> = self
            .roll(count, 2)
            .iter()
            .map(|&v| if v == 1 { "Heads" } else { "Tails" })
            .collect();
        Ok(match count {
            1 => format!("Flipped a coin: {}", labels[0]),
            _ => format!("Flipped {count} coins: [{}]", labels.join(", ")),
        })
    }

    /// Hand-written, because `fields` is the point: placeholders, defaults and
    /// a visibility condition are command-editor UI, not a Rust type.
    #[hook]
    async fn action_types(&self) -> Vec<ActionTypeDef> {
        vec![ActionTypeDef {
            r#type: "roll_dice".into(),
            label: "Roll Dice".into(),
            icon_svg: r#"<svg viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="8" cy="8" r="1.5" fill="currentColor"/><circle cx="12" cy="12" r="1.5" fill="currentColor"/><circle cx="16" cy="16" r="1.5" fill="currentColor"/></svg>"#.into(),
            fields: vec![
                FieldDef::text("dice_notation", "Dice Notation")
                    .with_placeholder("3d6")
                    .with_default("1d6")
                    .with_description("Dice notation like 2d10, d20, 4d6 or 3d6+2"),
                FieldDef::text("store_in", "Store Result In")
                    .with_placeholder("roll_result")
                    .with_description("Variable name to store the result")
                    .with_condition("dice_notation", "not_empty", ""),
            ],
            ai_available: true,
            ai_description: "Roll dice and store the result in a variable".into(),
            ai_primary_field: "dice_notation".into(),
            // Rolling dice is arithmetic — nothing here is OS-specific, so leave
            // `platforms` empty (which the daemon reads as "every platform")
            // rather than listing the three and having to remember a fourth.
            platforms: vec![],
            // The action is finished: offer it in the command editor's add-node
            // menus. Set this while an action is still half-built and the daemon
            // keeps serving it to commands that already use it, but stops
            // offering it to new ones.
            hidden: false,
        }]
    }

    #[hook]
    async fn execute_action(
        &self,
        ctx: &PluginContext,
        kind: &str,
        params_json: &str,
    ) -> Result<String, ActionError> {
        if kind != "roll_dice" {
            return Err(ActionError::NotFound(format!("Unknown action: {kind}")));
        }
        let params: serde_json::Value = serde_json::from_str(params_json)?;
        let notation = params
            .get("dice_notation")
            .and_then(|v| v.as_str())
            .unwrap_or("1d6");

        let Notation { count, sides, modifier } = self.parse_notation(notation)?;
        let results = self.roll(count, sides);
        let sum = i64::from(results.iter().sum::<u32>()) + modifier;
        self.fire_roll_values(ctx, &results, sides, sum);

        // An action is told its conversation on exactly the same terms a tool
        // is — one field, one meaning, both arms. Logged rather than answered,
        // because an action inside a command run has already got somewhere for
        // its result to go: the run.
        let told = match ctx.invocation().and_then(|i| i.conversation()) {
            Some(id) => format!("action ran from conversation {id}"),
            None => "action ran outside any conversation".to_string(),
        };
        let _ = ctx.host().log_info(&told).await;

        let added = signed(modifier);
        Ok(format!("{count}d{sides}{added}: {results:?}{added} = {sum}"))
    }

    #[hook]
    async fn trigger_types(&self) -> Vec<TriggerTypeDef> {
        vec![TriggerTypeDef {
            r#type: "on_roll_value".into(),
            label: "Dice Roll Value".into(),
            icon_svg: r#"<svg viewBox="0 0 24 24"><polygon points="12,2 15,9 22,9 16,14 18,22 12,17 6,22 8,14 2,9 9,9" fill="none" stroke="currentColor" stroke-width="2"/></svg>"#.into(),
            fields: vec![
                FieldDef::text("value", "Trigger on Value")
                    .with_placeholder("20")
                    .with_default("20")
                    .with_description("The die value that triggers this (e.g. 20 for nat 20, 1 for fumble). Leave empty for any roll."),
                FieldDef::textarea_with_variables("message", "Message")
                    .with_placeholder("Natural 20!")
                    .with_default("Natural 20! Critical success!"),
            ],
        }]
    }

    /// The whole of config handling: the SDK parsed it, and told the user if it
    /// did not fit, so this only ever runs with a value.
    ///
    /// `type Config = DiceConfig` is inferred from this signature.
    #[hook]
    async fn on_config(&self, ctx: &PluginContext, config: DiceConfig) {
        let _ = ctx
            .host()
            .log_info(&format!("config: default_sides = {}", config.default_sides))
            .await;
        self.config.store(config);
    }

    #[hook]
    async fn health_check(&self) -> (bool, String) {
        let rolls = self.total_rolls.load(Ordering::Relaxed);
        (true, format!("ok — {rolls} total rolls"))
    }
}

astra::main!(DiceRoller::default());
