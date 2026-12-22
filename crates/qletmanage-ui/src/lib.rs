pub mod components;
pub mod screens;
pub mod state;
pub mod theme;

pub use screens::render_app;
pub use state::{
    AnalyzerDraftState, ConfirmAction, GitHubProfileDraft, QueuedUpload, RepoFileEntryInfo,
    RepoReleaseInfo, RepoSortMode, RepoWorkflowRunInfo, ToastMessage, UiAction, UiState,
};
pub use theme::QletTheme;

#[cfg(test)]
mod tests {
    use super::*;
    use qletmanage_core::AppSettings;

    #[test]
    fn ui_smoke_renders_all_nav_sections() {
        let ctx = egui::Context::default();
        let mut state = UiState::new(AppSettings {
            first_run_completed: true,
            ..Default::default()
        });

        let sections = [
            qletmanage_core::NavSection::Overview,
            qletmanage_core::NavSection::UploadCenter,
            qletmanage_core::NavSection::Repositories,
            qletmanage_core::NavSection::GitChanges,
            qletmanage_core::NavSection::BranchesHistory,
            qletmanage_core::NavSection::SecurityCenter,
            qletmanage_core::NavSection::ProjectAnalyzer,
            qletmanage_core::NavSection::Activity,
            qletmanage_core::NavSection::Automation,
            qletmanage_core::NavSection::Settings,
        ];

        for theme in [
            qletmanage_core::ThemeMode::WarmDark,
            qletmanage_core::ThemeMode::WarmLight,
            qletmanage_core::ThemeMode::HighContrastWarmDark,
            qletmanage_core::ThemeMode::MidnightSlate,
            qletmanage_core::ThemeMode::ForestPine,
            qletmanage_core::ThemeMode::NordicFrost,
        ] {
            state.settings.theme = theme;
            for section in sections {
                state.active_nav = section;
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    let _actions = render_app(ctx, &mut state);
                });
            }
        }
    }

    #[test]
    fn ui_smoke_renders_modals_and_high_contrast_theme() {
        let ctx = egui::Context::default();
        let mut state = UiState::new(AppSettings {
            first_run_completed: false,
            theme: qletmanage_core::ThemeMode::HighContrastWarmDark,
            reduced_motion: true,
            ..Default::default()
        });
        state.show_create_repo_modal = true;
        state.pending_vt_upload = Some((std::path::PathBuf::from("secret.env"), true));
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let _actions = render_app(ctx, &mut state);
        });
    }
}
