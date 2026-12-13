//! An agent's own picture (docs/agents.md, "Its picture"): a PNG the person picks goes up
//! as their file, the crop shows it under a circle to drag and zoom, and Save sends the
//! file and the square under the circle, in the picture's pixels, with `agent.update`.
//! The instance makes it round and keeps it; the crop only says which square.

use std::rc::Rc;

use serde_json::{json, Value};

use super::{s, Model};

/// The ids of the upload and of the `agent.update` that saves it.
const UP: &str = "app.picture_up";
pub const SAVE: &str = "app.picture";
/// The most the crop zooms in: the circle over a quarter of the picture's shorter side.
pub const ZOOM_MOST: f32 = 4.;

/// A picture gone up for the agent being edited, under the crop's circle.
#[derive(Clone, Debug, PartialEq)]
pub struct Cropping {
    pub agent: String,
    /// Where the picture is on this computer, to draw it, and its file on the instance.
    pub path: String,
    pub file: String,
    /// Its size in pixels as it shows.
    pub width: f32,
    pub height: f32,
    /// The middle of the circle, in its pixels, and how far it's zoomed: at 1 the circle
    /// is as wide as its shorter side.
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Cropping {
    fn new(agent: &str, path: &str, file: &str, width: f32, height: f32) -> Self {
        Cropping {
            agent: agent.into(),
            path: path.into(),
            file: file.into(),
            width,
            height,
            x: width / 2.,
            y: height / 2.,
            zoom: 1.,
        }
    }

    /// The side of the square under the circle, in the picture's pixels.
    pub fn side(&self) -> f32 {
        self.width.min(self.height) / self.zoom
    }

    /// Pixels on screen to one of the picture's, under a circle `hole` across.
    pub fn scale(&self, hole: f32) -> f32 {
        hole / self.side()
    }

    /// Moves the picture by (dx, dy) on screen, under a circle `hole` across. The
    /// circle stays on the picture.
    pub fn drag(&mut self, dx: f32, dy: f32, hole: f32) {
        let k = self.scale(hole);
        self.x -= dx / k;
        self.y -= dy / k;
        self.keep_in();
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(1., ZOOM_MOST);
        self.keep_in();
    }

    fn keep_in(&mut self) {
        let half = self.side() / 2.;
        self.x = self.x.clamp(half, (self.width - half).max(half));
        self.y = self.y.clamp(half, (self.height - half).max(half));
    }

    /// The square under the circle, as `agent.update`'s `crop` takes it.
    pub fn crop(&self) -> Value {
        let side = self.side();
        json!({
            "x": (self.x - side / 2.).round(),
            "y": (self.y - side / 2.).round(),
            "side": side.round(),
        })
    }
}

#[derive(Default)]
pub struct Picture {
    pub cropping: Option<Cropping>,
    /// The upload on its way: its id, the agent and the picture's path here.
    up: Option<(String, String, String)>,
}

impl Picture {
    /// Whether a picture is going up for `agent`.
    pub fn going_up(&self, agent: &str) -> bool {
        self.up.as_ref().is_some_and(|(_, a, _)| a == agent)
    }
}

impl Model {
    /// Sends the picture the person picked for the agent being edited: once it's up,
    /// the crop shows it. Crop picture's Choose another… keeps the crop open on the one
    /// before until then.
    pub fn pick_picture(&mut self, path: &str) -> Option<Value> {
        let agent = self.editing.clone()?;
        let id = self.id(UP);
        self.legacy_looks.errors.remove(&agent);
        self.picture.up = Some((id.clone(), agent, path.to_string()));
        Some(json!({"t": "file.upload", "id": id, "path": path}))
    }

    /// The crop's Cancel: nothing changes.
    pub fn cancel_picture(&mut self) {
        self.picture.cropping = None;
        self.picture.up = None;
    }

    /// The crop's Save: the file and the square under the circle, which the instance
    /// makes the agent's round picture and its shape.
    pub fn save_picture(&mut self) -> Option<Value> {
        let c = self.picture.cropping.take()?;
        let id = self.id(SAVE);
        self.legacy_looks
            .picking(&c.agent, &id, crate::loops::PICTURE);
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {
            "agent": c.agent, "picture": c.file, "crop": c.crop()}}),
        )
    }

    /// The big picture's Remove image: the agent's picture goes, and showing it, the
    /// agent shows its automatic Loop again.
    pub fn remove_picture(&mut self) -> Option<Value> {
        let agent = self.editing.clone()?;
        let a = self.agent(&agent)?;
        if a.picture.is_empty() {
            return None;
        }
        let showing = a.shape == crate::loops::PICTURE;
        let id = self.id(SAVE);
        if showing {
            self.legacy_looks.picking(&agent, &id, "");
        }
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {
            "agent": agent, "picture": ""}}),
        )
    }

    /// The picture's upload, answered: the crop opens on it, or why it can't goes
    /// where the look's other problems do. Gives whether it was this.
    pub(super) fn picture_up(&mut self, id: &str, f: &Value) -> bool {
        if !self.picture.up.as_ref().is_some_and(|(up, _, _)| up == id) {
            return false;
        }
        let (_, agent, path) = self.picture.up.take().unwrap();
        let file = f.get("file");
        let size = |k: &str| file.and_then(|v| v.get(k)).and_then(Value::as_f64);
        match (f.get("error"), file, size("width"), size("height")) {
            (None, Some(v), Some(w), Some(h)) if w > 0. && h > 0. => {
                self.picture.cropping = Some(Cropping::new(
                    &agent,
                    &path,
                    &s(v, "file"),
                    w as f32,
                    h as f32,
                ));
            }
            (Some(e), _, _, _) => {
                self.picture.cropping = None;
                self.legacy_looks.errors.insert(agent, s(e, "message"));
            }
            _ => {
                self.picture.cropping = None;
                self.legacy_looks.errors.insert(
                    agent,
                    "That isn't a picture loom can read: pick a PNG.".into(),
                );
            }
        }
        true
    }

    /// The picture `agent.update` kept, or that it took away, from its answer, so it's
    /// fetched and shows, or goes, before the agent's list comes again.
    pub(super) fn picture_saved(&mut self, id: &str, f: &Value) {
        if !id.starts_with(SAVE) || id.starts_with(UP) {
            return;
        }
        let Some(agent) = f.pointer("/value/agent") else {
            return;
        };
        let (who, sha) = (s(agent, "id"), s(agent, "picture"));
        let path = self.files.get(&sha).cloned().filter(|_| !sha.is_empty());
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == who)
        {
            a.picture = sha;
            a.picture_path = path;
        }
    }

    /// A file fetched: each agent whose picture it is draws it now.
    pub(super) fn picture_came(&mut self, sha: &str, path: &str) {
        if !self
            .agents
            .iter()
            .any(|a| a.picture == sha && a.picture_path.as_deref() != Some(path))
        {
            return;
        }
        for a in Rc::make_mut(&mut self.agents)
            .iter_mut()
            .filter(|a| a.picture == sha)
        {
            a.picture_path = Some(path.to_string());
        }
    }

    /// The agents' pictures that aren't here yet, to fetch whole.
    pub(super) fn agent_pictures(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for a in self.agents.iter() {
            if !a.picture.is_empty()
                && !self.files.contains_key(&a.picture)
                && !out.contains(&a.picture)
            {
                out.push(a.picture.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{Cropping, ZOOM_MOST};
    use crate::model::Model;
    use serde_json::json;

    fn with_agent() -> Model {
        let mut m = Model::default();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a", "name": "Biscuit", "color": "apricot"}]}));
        m.editing = Some("a".into());
        m
    }

    #[test]
    fn a_picked_picture_goes_up_and_opens_the_crop() {
        let mut m = with_agent();
        let up = m.pick_picture("C:/p/cat.png").unwrap();
        assert_eq!(up["t"], "file.upload");
        assert_eq!(up["path"], "C:/p/cat.png");
        assert!(m.picture.going_up("a"));
        m.take(&json!({"t": "core.file", "id": up["id"], "file":
            {"file": "aa", "name": "cat.png", "mime": "image/png", "size": 9, "width": 600, "height": 300}}));
        let c = m.picture.cropping.clone().unwrap();
        assert_eq!(
            (c.file.as_str(), c.path.as_str(), c.agent.as_str()),
            ("aa", "C:/p/cat.png", "a")
        );
        // The biggest square in its middle, to start.
        assert_eq!(c.crop(), json!({"x": 150.0, "y": 0.0, "side": 300.0}));
        let save = m.save_picture().unwrap();
        assert_eq!(save["name"], "agent.update");
        assert_eq!(save["args"]["picture"], "aa");
        assert_eq!(save["args"]["crop"]["side"], 300.0);
        assert!(m.picture.cropping.is_none());
        // Saved, the agent has the picture it kept, and it's fetched.
        m.take(&json!({"t": "result", "id": save["id"], "value":
            {"agent": {"id": "a", "name": "Biscuit", "shape": "picture", "picture": "bb"}}}));
        let a = m.agent("a").unwrap();
        assert_eq!((a.shape.as_str(), a.picture.as_str()), ("picture", "bb"));
        assert!(crate::loops::picture_of(a).is_none());
        let gets = m.file_fetches();
        let get = gets.iter().find(|g| g["file"] == "bb").unwrap().clone();
        m.take(&json!({"t": "core.file", "id": get["id"], "path": "C:/data/files/bb/picture.png"}));
        assert_eq!(
            crate::loops::picture_of(m.agent("a").unwrap()),
            Some("C:/data/files/bb/picture.png")
        );
        // Another device's list has it too.
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a", "name": "Biscuit", "shape": "picture", "picture": "bb"}]}));
        assert!(crate::loops::picture_of(m.agent("a").unwrap()).is_some());
    }

    #[test]
    fn a_file_that_isnt_a_picture_says_so_and_cancel_drops_the_crop() {
        let mut m = with_agent();
        let up = m.pick_picture("C:/p/notes.txt").unwrap();
        m.take(&json!({"t": "core.file", "id": up["id"], "file":
            {"file": "cc", "name": "notes.txt", "mime": "text/plain", "size": 9}}));
        assert!(m.picture.cropping.is_none());
        assert!(m.legacy_looks.errors.contains_key("a"));
        let up = m.pick_picture("C:/p/cat.png").unwrap();
        assert!(!m.legacy_looks.errors.contains_key("a"));
        m.take(&json!({"t": "core.file", "id": up["id"], "file":
            {"file": "aa", "width": 40, "height": 40}}));
        m.cancel_picture();
        assert!(m.picture.cropping.is_none() && m.save_picture().is_none());
    }

    #[test]
    fn remove_image_takes_the_picture_away_and_its_loop_shows_again() {
        let mut m = with_agent();
        assert!(m.remove_picture().is_none());
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a", "name": "Biscuit", "shape": "picture", "picture": "bb"}]}));
        let gone = m.remove_picture().unwrap();
        assert_eq!(gone["name"], "agent.update");
        assert_eq!(gone["args"], json!({"agent": "a", "picture": ""}));
        m.take(&json!({"t": "result", "id": gone["id"], "value":
            {"agent": {"id": "a", "name": "Biscuit", "shape": "", "picture": ""}}}));
        let a = m.agent("a").unwrap();
        assert_eq!((a.shape.as_str(), a.picture.as_str()), ("", ""));
        assert_eq!(crate::loops::character(a), Some("Biscuit"));
    }

    #[test]
    fn choose_another_keeps_the_crop_open_until_the_next_is_up() {
        let mut m = with_agent();
        let up = m.pick_picture("C:/p/cat.png").unwrap();
        m.take(&json!({"t": "core.file", "id": up["id"], "file":
            {"file": "aa", "width": 40, "height": 40}}));
        let up = m.pick_picture("C:/p/dog.png").unwrap();
        assert_eq!(m.picture.cropping.as_ref().unwrap().file, "aa");
        m.take(&json!({"t": "core.file", "id": up["id"], "file":
            {"file": "dd", "width": 80, "height": 50}}));
        assert_eq!(m.picture.cropping.as_ref().unwrap().file, "dd");
    }

    #[test]
    fn the_circle_stays_on_the_picture_as_it_moves_and_zooms() {
        let mut c = Cropping::new("a", "p", "f", 600., 300.);
        // Under a circle 150 across, a picture pixel is half a screen pixel.
        assert_eq!(c.scale(150.), 0.5);
        c.drag(1000., 0., 150.);
        assert_eq!(c.crop(), json!({"x": 0.0, "y": 0.0, "side": 300.0}));
        c.set_zoom(2.);
        c.drag(-50., -50., 150.);
        assert_eq!(c.crop(), json!({"x": 125.0, "y": 125.0, "side": 150.0}));
        c.set_zoom(99.);
        assert_eq!(c.zoom, ZOOM_MOST);
        c.set_zoom(1.);
        assert_eq!(c.crop()["y"], 0.0);
    }
}
