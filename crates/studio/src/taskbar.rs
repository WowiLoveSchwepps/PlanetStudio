//! Avancement affiché sur l'icône de l'application, dans la barre des tâches de Windows
//! (`ITaskbarList3`). Ce n'est qu'un décor : s'il manque, l'export continue sans lui.

use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TaskbarList, TBPFLAG, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL,
};

/// Pas de la barre : l'icône fait quelques dizaines de pixels de large.
const STEPS: u64 = 1000;

/// Ce que montre l'icône ; les avancements vont de 0 à 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Bar {
    #[default]
    Hidden,
    /// travail en cours, sans avancement connu : la barre pulse
    Busy,
    /// barre qui se remplit (couleur d'accentuation sous Windows 11)
    Running(f32),
    /// rouge, barre pleine
    Failed,
    // pas d'état « en pause » (TBPF_PAUSED) pour un export qu'on arrête : Windows 11 le fait clignoter
}

/// Icône de la fenêtre dans la barre des tâches ; `default()` : aucune fenêtre, rien ne s'affiche.
#[derive(Default)]
pub struct Taskbar {
    window: Option<HWND>,
    /// créée au premier affichage, sur le fil de la fenêtre (winit y a déjà préparé COM)
    list: Option<ITaskbarList3>,
    shown: Bar,
}

impl Taskbar {
    pub fn new(window: &impl HasWindowHandle) -> Self {
        let window = match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => Some(HWND(h.hwnd.get() as *mut _)),
            _ => None,
        };
        Self { window, ..Default::default() }
    }

    /// À appeler sur le fil de la fenêtre ; sans effet si la barre montre déjà cela.
    pub fn show(&mut self, bar: Bar) {
        let bar = bar.rounded();
        let Some(window) = self.window.filter(|_| bar != self.shown) else { return };
        if self.list.is_none() {
            self.list = connect().ok();
        }
        let Some(list) = &self.list else {
            // pas de barre des tâches ici : inutile de réessayer à chaque image
            self.window = None;
            return;
        };
        let (state, value) = bar.command();
        unsafe {
            if state != self.shown.command().0 {
                let _ = list.SetProgressState(window, state);
            }
            if let Some(p) = value {
                let _ = list.SetProgressValue(window, (p as f64 * STEPS as f64).round() as u64, STEPS);
            }
        }
        self.shown = bar;
    }
}

impl Bar {
    /// État de la barre pour Windows, et sa valeur s'il en a une.
    fn command(self) -> (TBPFLAG, Option<f32>) {
        match self {
            Bar::Hidden => (TBPF_NOPROGRESS, None),
            Bar::Busy => (TBPF_INDETERMINATE, None),
            Bar::Running(p) => (TBPF_NORMAL, Some(p)),
            Bar::Failed => (TBPF_ERROR, Some(1.0)),
        }
    }

    /// Avancement borné et arrondi au pas de la barre.
    fn rounded(self) -> Self {
        match self {
            Bar::Running(p) => Bar::Running((p.clamp(0.0, 1.0) * STEPS as f32).round() / STEPS as f32),
            b => b,
        }
    }
}

fn connect() -> windows::core::Result<ITaskbarList3> {
    unsafe {
        let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        list.HrInit()?;
        Ok(list)
    }
}
