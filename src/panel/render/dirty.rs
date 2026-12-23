use super::super::Panel;

impl Panel {
    pub fn is_dirty(&self) -> bool {
        self.root.is_dirty()
    }
}