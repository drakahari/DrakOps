mod app_icon;
mod epi_integration;
mod event_loop_context;
pub mod run;

/// File storage which can be used by native backends.
#[cfg(feature = "persistence")]
pub mod file_storage;

pub(crate) mod winit_integration;

#[cfg(feature = "glow")]
mod glow_integration;

#[cfg(feature = "wgpu")]
mod wgpu_integration;

// DrakOps menu clipboard bridge. Use the same native clipboard as the normal
// platform paste chord (Smithay on Wayland, arboard on X11/Cocoa). The tagged
// one-frame result is never injected into the generic keyboard event stream.
fn drakops_clipboard_reply(ctx: &egui::Context, state: &mut egui_winit::State) {
    let request=ctx.data_mut(|data|data.remove_temp::<u64>(egui::Id::new("drakops-clipboard-request")));
    if let Some(ticket)=request {
        let text=state.clipboard_text();
        ctx.data_mut(|data|data.insert_temp(egui::Id::new("drakops-clipboard-reply"),(ticket,text)));
        ctx.request_repaint();
    }
}
