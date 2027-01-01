//! wry 0.58.2 只公开 Started/Finished，不把折叠动画或经过时间当加载百分比。
#[derive(Default)]
pub struct PageLoadState {
    loading: bool,
    current_url: String,
}

impl PageLoadState {
    pub fn started(&mut self, url: &str) {
        self.loading = true;
        self.current_url = url.to_owned();
    }
    pub fn navigated(&mut self, url: &str) {
        if self.loading {
            self.current_url = url.to_owned();
        }
    }
    pub fn finished(&mut self, url: &str) {
        if self.current_url == url {
            self.loading = false;
        }
    }
    pub fn is_loading(&self) -> bool {
        self.loading
    }
}
