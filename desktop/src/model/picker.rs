use super::{json, s, Model, Value};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub value: String,
    pub name: String,
    pub description: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Setting {
    pub id: String,
    pub category: String,
    pub name: String,
    pub value: String,
    pub options: Vec<Choice>,
}

impl Setting {
    pub fn label(&self, value: &str) -> String {
        self.options
            .iter()
            .find(|v| v.value == value)
            .map(|v| v.name.clone())
            .unwrap_or_else(|| value.to_owned())
    }
}

type Values = BTreeMap<String, String>;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Brain {
    pub name: String,
    pub title: String,
    pub default_label: String,
    pub options: Vec<Setting>,
    pub defaults: Values,
    pub config: Values,
}

impl Brain {
    pub fn model(&self) -> Option<&Setting> {
        self.options.iter().find(|o| o.category == "model")
    }

    pub fn default_for<'a>(&'a self, setting: &'a Setting) -> &'a str {
        self.defaults
            .get(&setting.id)
            .filter(|v| setting.options.iter().any(|c| c.value == **v))
            .unwrap_or(&setting.value)
    }

    pub fn selected<'a>(&'a self, setting: &'a Setting) -> &'a str {
        self.config
            .get(&setting.id)
            .map_or_else(|| self.default_for(setting), String::as_str)
    }

    pub fn words(&self, default: bool) -> String {
        if default && !self.default_label.is_empty() {
            return self.default_label.clone();
        }
        let labels = ["model", "thought_level"]
            .into_iter()
            .filter_map(|key| {
                let o = self.options.iter().find(|o| o.category == key)?;
                Some(o.label(if default {
                    self.default_for(o)
                } else {
                    self.selected(o)
                }))
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        match &labels[..] {
            [model, effort] if model.ends_with(&format!(" {effort}")) => model.clone(),
            _ => labels.join(" · "),
        }
    }

    pub fn rows(&self, query: &str, all: bool) -> Vec<&Choice> {
        let Some(m) = self.model() else { return vec![] };
        let query = query.trim().to_lowercase();
        let provider = self.title.to_lowercase();
        let mut rows: Vec<_> = m
            .options
            .iter()
            .filter(|v| {
                query.is_empty()
                    || query.split_whitespace().all(|part| {
                        provider.contains(part)
                            || v.name.to_lowercase().contains(part)
                            || v.value.to_lowercase().contains(part)
                    })
            })
            .collect();
        if !all && query.is_empty() {
            rows.sort_by_key(|v| v.value != self.selected(m));
            rows.truncate(2);
        } else if !query.is_empty() {
            rows.sort_by_key(|v| v.name.to_lowercase().find(&query).unwrap_or(usize::MAX));
        }
        rows
    }
}

#[derive(Default)]
pub struct Picker {
    pub agent: String,
    pub chat: Option<String>,
    pub editor: bool,
    pub programs: Vec<Brain>,
    pub selected: String,
    pub all: Option<String>,
    pub include: bool,
    pub error: Option<String>,
    pub pending: String,
    pub saving: bool,
    preview: bool,
    previewing: String,
    original: Values,
    original_program: String,
}

impl Picker {
    pub fn selected(&self) -> Option<&Brain> {
        self.programs.iter().find(|b| b.name == self.selected)
    }

    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn changed(&self) -> bool {
        self.selected().is_some_and(|b| {
            self.include || b.name != self.original_program || b.config != self.original
        })
    }
}

impl Model {
    pub fn open_picker(&mut self, editor: bool) -> Option<Value> {
        self.preview_wanted = None;
        self.picker_saved = false;
        let (agent, chat) = if editor {
            (self.editing.clone()?, self.editor_chat())
        } else {
            (self.selected.clone()?, self.conversation())
        };
        let id = self.id("app.picker");
        let frame = json!({"t":"cmd","name":"acp.picker","id":id,"args":{"agent":agent,"conversation":chat,"editor":editor}});
        self.picker = Picker {
            agent,
            chat,
            editor,
            pending: id,
            ..Default::default()
        };
        Some(frame)
    }

    pub fn preview_models(&mut self, name: &str, model: Option<String>) -> Option<Value> {
        if !self.picker.preview || self.picker.saving {
            return None;
        }
        let id = self.id("app.preview");
        self.picker.pending = id.clone();
        self.picker.previewing = name.to_owned();
        self.picker.error = None;
        Some(json!({"t":"cmd","name":"acp.models","id":id,"args":{"program":name,"model":model}}))
    }

    pub fn refresh_models(&mut self, name: &str) -> Option<Value> {
        let model = self
            .picker
            .programs
            .iter()
            .find(|b| b.name == name)
            .and_then(|b| {
                let m = b.model()?;
                b.config
                    .get(&m.id)
                    .or_else(|| b.defaults.get(&m.id))
                    .cloned()
            });
        self.preview_models(name, model)
    }

    pub fn choose(&mut self, program: &str, key: &str, value: Option<&str>) -> Option<Value> {
        let picker = &mut self.picker;
        if picker.saving {
            return None;
        }
        let brain = picker.programs.iter_mut().find(|b| b.name == program)?;
        picker.selected = program.to_owned();
        picker.error = None;
        if let Some(v) = value {
            brain.config.insert(key.into(), v.to_owned());
        } else {
            brain.config.remove(key);
        }
        if brain.model().is_some_and(|m| m.id == key) {
            if value.is_none() {
                brain.config.clear();
            }
            let model = brain.model().map(|m| brain.selected(m).to_owned());
            return self.preview_models(program, model);
        }
        None
    }

    pub fn apply_picker(&mut self) -> Option<Value> {
        let id = self.id("app.pick_save");
        let chat = self.conversation();
        let p = &mut self.picker;
        if p.busy() || !p.changed() {
            return None;
        }
        let b = p.selected()?;
        let mut config = json!(b.config);
        let (name, args) = if p.editor {
            if b.name == p.original_program {
                for key in p.original.keys() {
                    if !b.config.contains_key(key) {
                        config[key] = Value::Null;
                    }
                }
            }
            (
                "agent.update",
                json!({"agent":p.agent,"acp_agent":b.name,"conversation":p.chat,"move_chat":p.include,"config":config}),
            )
        } else {
            if p.chat != chat || self.selected.as_deref() != Some(&p.agent) {
                return None;
            }
            (
                "conversation.move",
                json!({"conversation":p.chat,"program":b.name,"config":config}),
            )
        };
        p.pending = id.clone();
        p.saving = true;
        Some(json!({"t":"cmd","id":id,"name":name,"args":args}))
    }

    pub(super) fn picker_result(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with("app.chip_") {
            if self.chip_request == id {
                self.chip = read_programs(&f["value"])
                    .into_iter()
                    .find(|b| b.name == f["value"]["current"]);
            }
            return true;
        }
        if !["app.picker_", "app.preview_", "app.pick_save_"]
            .iter()
            .any(|k| id.starts_with(k))
        {
            return false;
        }
        let p = &mut self.picker;
        if id != p.pending {
            return true;
        }
        p.pending.clear();
        p.saving = false;
        if let Some(e) = f.get("error") {
            p.error = Some(s(e, "message"));
            return true;
        }
        let answer = &f["value"];
        if id.starts_with("app.picker_") {
            p.selected = s(answer, "current");
            p.preview = answer["preview"] == true;
            p.programs = read_programs(answer);
            p.original_program = p.selected.clone();
            p.original = p.selected().map(|b| b.config.clone()).unwrap_or_default();
            if p.preview && !p.editor {
                self.preview_wanted = p
                    .programs
                    .iter()
                    .find(|b| b.name == "devin" && b.model().is_none_or(|m| m.options.is_empty()))
                    .or_else(|| p.selected().filter(|b| b.options.is_empty()))
                    .map(|b| b.name.clone());
            }
        } else if id.starts_with("app.preview_") {
            if let Some(b) = p.programs.iter_mut().find(|b| b.name == p.previewing) {
                let mut next: Vec<Setting> =
                    serde_json::from_value(answer["options"].clone()).unwrap_or_default();
                if next.is_empty() {
                    return true;
                }
                for o in &mut next {
                    if o.category == "model" {
                        if let Some(old) = b.model() {
                            o.value = old.value.clone();
                        }
                    }
                }
                b.config.retain(|k, v| {
                    next.iter()
                        .any(|o| o.id == *k && o.options.iter().any(|c| c.value == *v))
                });
                b.options = next;
                if b.default_label.is_empty() {
                    b.default_label = b.words(true);
                }
            }
        } else {
            p.original_program = p.selected.clone();
            p.original = p.selected().map(|b| b.config.clone()).unwrap_or_default();
            p.include = false;
            if !p.editor {
                self.picker_saved = true;
            }
            self.chip_key = None;
        }
        true
    }
}

fn read_programs(answer: &Value) -> Vec<Brain> {
    answer["programs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let mut row = row.clone();
            if row["config"].is_null() {
                row["config"] = json!({});
            }
            if row["options"].is_null() {
                row["options"] = json!([]);
            }
            serde_json::from_value(row).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_models_and_search_reach_the_last_choice() {
        let mut m = Model::new();
        m.selected = Some("a".into());
        let request = m.open_picker(false).unwrap();
        let mut choices: Vec<_> = (0..170)
            .map(|i| json!({"name":format!("Model {i}"),"value":i.to_string()}))
            .collect();
        choices.push(json!({"name":"GPT-6.3 Astra","value":"astra-high"}));
        m.result(&json!({"id":request["id"],"value":{"current":"devin","programs":[{"name":"devin","title":"Devin","options":[{"category":"model","id":"model","value":"0","options":choices}]}]}}));
        let b = m.picker.selected().unwrap();
        assert_eq!(b.rows("", false).len(), 2);
        assert_eq!(b.rows("", true).len(), 171);
        assert_eq!(b.rows("6.3", true)[0].value, "astra-high");
        assert_eq!(b.rows("devin ASTRA", false).len(), 1);
    }
}
