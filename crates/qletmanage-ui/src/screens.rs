use crate::components::{
    card_title, danger_button, draw_account_avatar, draw_activity_bar_chart, draw_nav_icon,
    draw_qlet_logo, draw_spinner_arc, draw_upload_illustration, elevated_frame, format_bytes,
    kv_row, lerp_color, link_action_button, mini_stat_block, primary_button, progress_bar,
    secondary_button, status_chip, styled_checkbox, styled_text_input, tab_button,
    thin_health_bar,
};
use crate::state::{ConfirmAction, RepoSortMode, UiAction, UiState};
use crate::theme::QletTheme;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, Ui};
use qletmanage_core::{
    AppearanceMode, ConflictPolicy, ConnectionState, CreateRepoRequest, NavSection, RepoVisibility,
    ScanStatus, Severity, ThemePalette,
};
use std::path::PathBuf;

#[allow(dead_code)]
fn responsive_two_cols(
    ui: &mut Ui,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    if ui.available_width() >= 740.0 {
        ui.columns(2, |cols| {
            left(&mut cols[0]);
            right(&mut cols[1]);
        });
    } else {
        left(ui);
        ui.add_space(10.0);
        right(ui);
    }
}

fn render_repo_row(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
    repo: &qletmanage_core::RepositorySummary,
    allow_delete: bool,
) {
    let is_selected = state
        .selected_repo
        .as_ref()
        .is_some_and(|s| s.full_name == repo.full_name);

    elevated_frame(theme).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(&repo.full_name)
                    .strong()
                    .size(13.5)
                    .color(if is_selected {
                        theme.accent
                    } else {
                        theme.text_primary
                    }),
            );
            let (vis_lbl, vis_col) = match repo.visibility {
                RepoVisibility::Public => ("Public", theme.info),
                RepoVisibility::Private => ("Private", theme.warning),
                RepoVisibility::Internal => ("Internal", theme.accent),
            };
            status_chip(ui, theme, vis_lbl, vis_col);
            if let Some(lang) = &repo.language {
                status_chip(ui, theme, lang, theme.text_secondary);
            }
            ui.label(
                RichText::new(format!("* {}  |  {} KB", repo.stargazers_count, repo.size_kb))
                    .monospace()
                    .size(11.5)
                    .color(theme.text_muted),
            );
        });

        if let Some(desc) = repo.description.as_deref().filter(|d| !d.trim().is_empty()) {
            ui.add_space(3.0);
            ui.label(RichText::new(desc).size(12.0).color(theme.text_secondary));
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if secondary_button(
                ui,
                theme,
                if is_selected { "Selected" } else { "Details" },
            )
            .clicked()
            {
                actions.push(UiAction::SelectRepository(repo.clone()));
            }
            if secondary_button(ui, theme, "Open").clicked() {
                actions.push(UiAction::OpenUrl(repo.html_url.clone()));
            }
            if secondary_button(ui, theme, "Copy URL").clicked() {
                ui.ctx().copy_text(repo.clone_url.clone());
            }
            if secondary_button(ui, theme, "Clone").clicked() {
                actions.push(UiAction::CloneRepository { repo: repo.clone() });
            }
            if allow_delete && danger_button(ui, theme, "Delete").clicked() {
                state.pending_delete_repo = Some(repo.clone());
                state.delete_confirm_text.clear();
            }
        });
    });
    ui.add_space(6.0);
}

pub fn render_app(ctx: &egui::Context, state: &mut UiState) -> Vec<UiAction> {
    let active_mode = state.active_theme();
    let theme = QletTheme::from_mode(active_mode);
    let theme_key = (active_mode, state.settings.reduced_motion);
    let needs_style = ctx.data_mut(|d| {
        let prev = d.get_temp::<(qletmanage_core::ThemeMode, bool)>(egui::Id::new(
            "qlet_applied_theme_key",
        ));
        if prev != Some(theme_key) {
            d.insert_temp(egui::Id::new("qlet_applied_theme_key"), theme_key);
            true
        } else {
            false
        }
    });
    if needs_style {
        theme.apply_to_ctx(ctx, state.settings.reduced_motion);
    }

    let mut actions = Vec::new();

    let is_hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let any_active_anim = state.staging_busy
        || state.upload_busy
        || state.repos_loading
        || state.security_busy
        || state.git_busy
        || is_hovering_files;
    if any_active_anim && !state.settings.reduced_motion {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::R)) {
        match state.active_nav {
            NavSection::GitChanges | NavSection::BranchesHistory => {
                actions.push(UiAction::RefreshGitStatus);
            }
            _ => {
                actions.push(UiAction::RefreshRepositories);
            }
        }
    }

    // Handle OS drag-and-drop into Upload Center
    let dropped: Vec<PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .filter_map(|f| f.path.clone())
            .collect()
    });
    if !dropped.is_empty() {
        state.active_nav = NavSection::UploadCenter;
        actions.push(UiAction::StageDroppedPaths(dropped));
    }

    // Left Persistent Sidebar
    egui::SidePanel::left("qlet_sidebar")
        .resizable(false)
        .exact_width(220.0)
        .frame(
            Frame::new()
                .fill(theme.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, theme.border_subtle))
                .inner_margin(Margin::same(12)),
        )
        .show(ctx, |ui| {
            render_sidebar(ui, &theme, state, &mut actions);
        });

    // Top Header Bar
    egui::TopBottomPanel::top("qlet_header")
        .frame(
            Frame::new()
                .fill(theme.app_bg)
                .stroke(Stroke::new(1.0_f32, theme.border_subtle))
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ctx, |ui| {
            render_header(ui, &theme, state, &mut actions);
        });

    // Main Workspace
    egui::CentralPanel::default()
        .frame(
            Frame::new()
                .fill(theme.app_bg)
                .inner_margin(Margin::same(16)),
        )
        .show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| match state.active_nav {
                NavSection::Overview => render_overview(ui, &theme, state, &mut actions),
                NavSection::UploadCenter => render_upload_center(ui, &theme, state, &mut actions),
                NavSection::Repositories => render_repositories(ui, &theme, state, &mut actions),
                NavSection::GitChanges => render_git_changes(ui, &theme, state, &mut actions),
                NavSection::BranchesHistory => {
                    render_branches_history(ui, &theme, state, &mut actions)
                }
                NavSection::SecurityCenter => {
                    render_security_center(ui, &theme, state, &mut actions)
                }
                NavSection::ProjectAnalyzer => {
                    render_project_analyzer(ui, &theme, state, &mut actions)
                }
                NavSection::Activity => render_activity(ui, &theme, state),
                NavSection::Automation => render_automation(ui, &theme, state, &mut actions),
                NavSection::Settings => render_settings(ui, &theme, state, &mut actions),
            });
        });

    // Modals & Toasts
    render_modals(ctx, &theme, state, &mut actions);
    render_toasts(ctx, &theme, state);

    actions
}

fn render_sidebar(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal(|ui| {
        if let Some(tex) = &state.logo_texture {
            ui.add(
                egui::Image::new(tex)
                    .fit_to_exact_size(egui::vec2(28.0, 28.0))
                    .corner_radius(CornerRadius::same(7)),
            );
        } else {
            draw_qlet_logo(ui, theme, 28.0);
        }
        ui.vertical(|ui| {
            ui.label(
                RichText::new("QletManage")
                    .size(16.0)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.label(
                RichText::new("GitHub & Git Workspace")
                    .size(11.0)
                    .color(theme.text_muted),
            );
        });
    });

    ui.add_space(10.0);

    let nav_max_h = (ui.available_height() - 56.0).max(160.0);
    ScrollArea::vertical()
        .id_salt("sidebar_nav_scroll")
        .max_height(nav_max_h)
        .show(ui, |ui| {
            let groups: &[(&str, &[NavSection])] = &[
                (
                    "WORKSPACE",
                    &[
                        NavSection::Overview,
                        NavSection::UploadCenter,
                        NavSection::Repositories,
                    ],
                ),
                (
                    "GIT",
                    &[NavSection::GitChanges, NavSection::BranchesHistory],
                ),
                (
                    "SAFETY & INSIGHTS",
                    &[NavSection::SecurityCenter, NavSection::ProjectAnalyzer],
                ),
                (
                    "SYSTEM",
                    &[
                        NavSection::Activity,
                        NavSection::Automation,
                        NavSection::Settings,
                    ],
                ),
            ];

            for (group_title, items) in groups {
                ui.label(
                    RichText::new(*group_title)
                        .size(10.5)
                        .strong()
                        .color(theme.text_muted),
                );
                ui.add_space(3.0);
                for &item in *items {
                    let selected = state.active_nav == item;
                    let nav_id = ui.make_persistent_id(("nav_item", item.label()));
                    let desired = egui::vec2(ui.available_width(), 28.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());

                    let hover_t = ui
                        .ctx()
                        .animate_bool_responsive(nav_id.with("h"), resp.hovered());
                    let bg = if selected {
                        theme.nav_active_bg
                    } else {
                        lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t)
                    };

                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, CornerRadius::same(7), bg);
                    if selected {
                        let indicator = egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 2.0, rect.top() + 6.0),
                            egui::pos2(rect.left() + 5.0, rect.bottom() - 6.0),
                        );
                        painter.rect_filled(indicator, CornerRadius::same(2), theme.accent);
                    }

                    let icon_color = if selected {
                        theme.accent
                    } else if resp.hovered() {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    };
                    let text_color = if selected || resp.hovered() {
                        theme.text_primary
                    } else {
                        theme.text_secondary
                    };

                    let content_rect = rect.shrink2(egui::vec2(10.0, 0.0));
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                        ui.horizontal_centered(|ui| {
                            draw_nav_icon(ui, item, icon_color, 15.0);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(item.label())
                                    .size(13.0)
                                    .strong()
                                    .color(text_color),
                            );
                        });
                    });

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        state.active_nav = item;
                        actions.push(UiAction::Navigate(item));
                    }
                    ui.add_space(1.5);
                }
                ui.add_space(5.0);
            }
        });

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        let (footer_rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(120.0), 44.0),
            egui::Sense::click(),
        );
        let hover_t = ui.ctx().animate_bool_responsive(
            ui.make_persistent_id("sidebar_account_footer"),
            resp.hovered(),
        );
        let bg = lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t);
        let p = ui.painter_at(footer_rect);
        p.line_segment(
            [
                egui::pos2(footer_rect.left(), footer_rect.top()),
                egui::pos2(footer_rect.right(), footer_rect.top()),
            ],
            Stroke::new(1.0_f32, theme.border_subtle),
        );
        p.rect_filled(
            footer_rect.shrink2(egui::vec2(0.0, 2.0)),
            CornerRadius::same(7),
            bg,
        );

        let inner = footer_rect.shrink2(egui::vec2(6.0, 6.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.horizontal_centered(|ui| {
                draw_account_avatar(ui, theme, 28.0);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let title = state
                        .active_account()
                        .map(|a| format!("@{}", a.username))
                        .unwrap_or_else(|| "Not connected".to_string());
                    ui.label(
                        RichText::new(title)
                            .size(12.5)
                            .strong()
                            .color(theme.text_primary),
                    );
                    let (status_lbl, dot_col) = match state.connection_state {
                        ConnectionState::Online => ("Connected", theme.success),
                        ConnectionState::Offline => ("Offline • Click to setup", theme.text_muted),
                        ConnectionState::Authenticating => ("Authenticating...", theme.info),
                        ConnectionState::Error => ("Auth Error", theme.danger),
                    };
                    ui.horizontal(|ui| {
                        let (dot_r, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_r.center(), 3.0, dot_col);
                        ui.label(RichText::new(status_lbl).size(11.0).color(theme.text_muted));
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(">").size(13.0).color(theme.text_muted));
                });
            });
        });

        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            state.active_nav = NavSection::Settings;
        }
    });
}

fn render_header(ui: &mut Ui, theme: &QletTheme, state: &mut UiState, actions: &mut Vec<UiAction>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(state.active_nav.label())
                .size(20.0)
                .strong()
                .color(theme.text_primary),
        );

        ui.add_space(16.0);
        let search_w = (ui.available_width() - 340.0).clamp(160.0, 320.0);
        Frame::new()
            .fill(theme.surface_1)
            .stroke(Stroke::new(1.0_f32, theme.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.global_search)
                        .frame(false)
                        .hint_text("Search repositories, files, or findings...")
                        .desired_width(search_w),
                );
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let theme_btn_label = match state.settings.appearance_mode {
                AppearanceMode::System => "System Theme",
                AppearanceMode::Dark => "Dark Mode",
                AppearanceMode::Light => "Light Mode",
            };
            if secondary_button(ui, theme, theme_btn_label).clicked() {
                actions.push(UiAction::ToggleTheme);
            }

            let unread = state.notifications.iter().filter(|n| !n.read).count();
            let bell_label = if unread > 0 {
                format!("Alerts ({unread})")
            } else {
                "Alerts".to_string()
            };
            if secondary_button(ui, theme, &bell_label).clicked() {
                state.show_notifications_popover = !state.show_notifications_popover;
            }

            if !state.accounts.is_empty() {
                let current_name = state
                    .active_account()
                    .map(|a| format!("@{}", a.username))
                    .unwrap_or_else(|| "Select Account".to_string());
                egui::ComboBox::from_id_salt("header_account_switcher")
                    .selected_text(current_name)
                    .show_ui(ui, |ui| {
                        for acc in &state.accounts {
                            if ui
                                .selectable_label(acc.is_active, format!("@{}", acc.username))
                                .clicked()
                            {
                                actions.push(UiAction::SwitchGitHubAccount {
                                    account_id: acc.id.clone(),
                                });
                            }
                        }
                    });
            }
        });
    });

    if state.show_notifications_popover {
        ui.add_space(6.0);
        elevated_frame(theme).show(ui, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, theme, "Notification Center");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, theme, "Close").clicked() {
                        state.show_notifications_popover = false;
                    }
                    if secondary_button(ui, theme, "Mark all read").clicked() {
                        actions.push(UiAction::MarkAllNotificationsRead);
                    }
                });
            });
            ui.add_space(4.0);
            if state.notifications.is_empty() {
                ui.label(RichText::new("No notifications.").color(theme.text_muted));
            } else {
                for n in state.notifications.iter().take(5) {
                    ui.label(
                        RichText::new(format!(
                            "[{}] {}: {}",
                            n.severity.label(),
                            n.title,
                            n.message
                        ))
                        .color(theme.text_primary),
                    );
                }
            }
        });
    }
}

fn render_overview(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let staged_included = state.staged_items.iter().filter(|i| !i.excluded).count();
    let staged_bytes: u64 = state
        .staged_items
        .iter()
        .filter(|i| !i.excluded)
        .map(|i| i.size_bytes)
        .sum();
    let high_alerts = state
        .security_findings
        .iter()
        .filter(|f| f.severity >= Severity::High)
        .count();

    // Row 1: Workspace Status & Account Info (2 equal columns)
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.set_min_height(120.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Workspace Status")
                        .size(14.5)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.repos_loading {
                        draw_spinner_arc(ui, theme, 18.0, state.settings.reduced_motion);
                    } else if link_action_button(ui, theme, "Sync", false).clicked() {
                        actions.push(UiAction::RefreshRepositories);
                    }
                });
            });
            ui.add_space(10.0);

            ui.columns(4, |stats| {
                mini_stat_block(
                    &mut stats[0],
                    theme,
                    "Repositories",
                    &state.repositories.len().to_string(),
                    (state.repositories.len() as f32 / 20.0).min(1.0),
                    theme.info,
                );
                mini_stat_block(
                    &mut stats[1],
                    theme,
                    "Staged",
                    &staged_included.to_string(),
                    if staged_included > 0 { 0.85 } else { 0.1 },
                    theme.accent,
                );
                mini_stat_block(
                    &mut stats[2],
                    theme,
                    "Accounts",
                    &state.accounts.len().to_string(),
                    if state.accounts.is_empty() { 0.1 } else { 0.9 },
                    theme.success,
                );
                mini_stat_block(
                    &mut stats[3],
                    theme,
                    "Alerts",
                    &state.security_findings.len().to_string(),
                    if high_alerts > 0 { 0.9 } else { 0.15 },
                    if high_alerts > 0 {
                        theme.danger
                    } else {
                        theme.success
                    },
                );
            });

            ui.add_space(14.0);
            let conn_str = match state.connection_state {
                ConnectionState::Online => "Online (GitHub API)",
                ConnectionState::Offline => "Offline",
                ConnectionState::Authenticating => "Authenticating...",
                ConnectionState::Error => "Authentication Error",
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Connection")
                        .size(12.0)
                        .color(theme.text_muted),
                );
                ui.label(
                    RichText::new(conn_str)
                        .size(12.0)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.add_space(14.0);
                ui.label(RichText::new("Branch").size(12.0).color(theme.text_muted));
                ui.label(
                    RichText::new(&state.upload_branch)
                        .size(12.0)
                        .monospace()
                        .color(theme.text_primary),
                );
            });
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.set_min_height(120.0);
            ui.label(
                RichText::new("Account & Environment")
                    .size(14.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(8.0);
            let acc_name = state
                .active_account()
                .map(|a| format!("@{}", a.username))
                .unwrap_or_else(|| "Not connected".to_string());
            let scopes = state
                .active_account()
                .map(|a| {
                    if a.scopes.is_empty() {
                        "fine-grained / default".to_string()
                    } else {
                        a.scopes.join(", ")
                    }
                })
                .unwrap_or_else(|| "-".to_string());
            kv_row(ui, theme, "Account", &acc_name);
            kv_row(ui, theme, "Scopes", &scopes);
            kv_row(
                ui,
                theme,
                "Theme",
                &format!(
                    "{} ({})",
                    state.settings.theme_palette.label(),
                    state.settings.appearance_mode.label()
                ),
            );
            kv_row(
                ui,
                theme,
                "VirusTotal",
                if state.settings.virustotal_configured {
                    "Configured (Hash-first)"
                } else {
                    "Not configured"
                },
            );
            kv_row(
                ui,
                theme,
                "Staging",
                &state.settings.staging_dir.display().to_string(),
            );
            ui.horizontal(|ui| {
                if link_action_button(ui, theme, "Copy Path", false).clicked() {
                    ui.ctx()
                        .copy_text(state.settings.staging_dir.display().to_string());
                }
                if link_action_button(ui, theme, "Open Folder", false).clicked() {
                    actions.push(UiAction::OpenInExplorer(state.settings.staging_dir.clone()));
                }
            });
        });
    });

    ui.add_space(12.0);

    // Row 2: Upload & Quick Actions + Security Posture
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.set_min_height(118.0);
            ui.label(
                RichText::new("Upload & Publishing")
                    .size(14.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Staged payload")
                            .size(12.0)
                            .color(theme.text_muted),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format_bytes(staged_bytes))
                            .size(26.0)
                            .strong()
                            .monospace()
                            .color(theme.accent),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "{staged_included} file(s) ready • ZIP & folder safe staging"
                        ))
                        .size(12.0)
                        .color(theme.text_secondary),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if link_action_button(ui, theme, "Open Upload Center >", true).clicked() {
                            state.active_nav = NavSection::UploadCenter;
                        }
                        if link_action_button(ui, theme, "Create Repo >", false).clicked() {
                            state.active_nav = NavSection::Repositories;
                            state.show_create_repo_modal = true;
                        }
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_upload_illustration(
                        ui,
                        theme,
                        72.0,
                        state.staging_busy || state.upload_busy,
                        state.settings.reduced_motion,
                    );
                });
            });
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.set_min_height(118.0);
            ui.label(
                RichText::new("Security & Preflight")
                    .size(14.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Local secret scan & VirusTotal status")
                    .size(12.0)
                    .color(theme.text_muted),
            );
            ui.add_space(4.0);
            let sec_headline = if state.security_findings.is_empty() {
                "No Findings".to_string()
            } else {
                format!("{} Finding(s)", state.security_findings.len())
            };
            ui.label(
                RichText::new(sec_headline)
                    .size(26.0)
                    .strong()
                    .color(if high_alerts > 0 {
                        theme.danger
                    } else {
                        theme.success
                    }),
            );
            ui.add_space(8.0);
            let health_frac = if state.security_findings.is_empty() {
                1.0
            } else {
                (1.0 - (high_alerts as f32 * 0.2)).clamp(0.15, 0.9)
            };
            let bar_color = if high_alerts > 0 {
                theme.danger
            } else if state.security_findings.is_empty() {
                theme.success
            } else {
                theme.warning
            };
            thin_health_bar(ui, theme, health_frac, bar_color);
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{high_alerts} high/critical • {} VT verdicts",
                    state.vt_verdicts.len()
                ))
                .size(11.5)
                .color(theme.text_muted),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if link_action_button(ui, theme, "Security Center >", true).clicked() {
                    state.active_nav = NavSection::SecurityCenter;
                }
                if link_action_button(ui, theme, "Project Analyzer >", false).clicked() {
                    state.active_nav = NavSection::ProjectAnalyzer;
                }
            });
        });
    });

    ui.add_space(12.0);

    // Row 3: Full-width Activity & Upload Chart Card
    card_frame(ui, theme, |ui| {
        ui.horizontal(|ui| {
            if tab_button(ui, theme, "Activity Records", state.overview_chart_tab == 0).clicked() {
                state.overview_chart_tab = 0;
            }
            ui.add_space(8.0);
            if tab_button(ui, theme, "Recent Log", state.overview_chart_tab == 1).clicked() {
                state.overview_chart_tab = 1;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link_action_button(ui, theme, "View All >", false).clicked() {
                    state.active_nav = NavSection::Activity;
                }
            });
        });
        ui.add_space(8.0);

        if state.overview_chart_tab == 0 {
            let total = state.activities.len();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Recorded operations")
                        .size(12.5)
                        .color(theme.text_secondary),
                );
                ui.label(
                    RichText::new(total.to_string())
                        .size(18.0)
                        .strong()
                        .monospace()
                        .color(theme.accent),
                );
            });
            ui.add_space(6.0);
            let uploads = state
                .activities
                .iter()
                .filter(|a| a.kind == "upload")
                .count() as f32;
            let github = state
                .activities
                .iter()
                .filter(|a| a.kind == "github")
                .count() as f32;
            let git = state.activities.iter().filter(|a| a.kind == "git").count() as f32;
            let sec = state.security_findings.len() as f32;
            let max_v = [uploads, github, git, sec, 1.0]
                .into_iter()
                .fold(1.0_f32, f32::max);
            let bars = [
                ("Uploads", uploads / max_v),
                ("GitHub", github / max_v),
                ("Git Ops", git / max_v),
                ("Findings", sec / max_v),
                ("VT Checks", (state.vt_verdicts.len() as f32) / max_v),
            ];
            draw_activity_bar_chart(ui, theme, &bars);
        } else if state.activities.is_empty() {
            ui.label(
                RichText::new(
                    "No recorded operations yet. Stage a project or sync GitHub to begin.",
                )
                .color(theme.text_muted),
            );
        } else {
            for act in state.activities.iter().take(6) {
                ui.horizontal(|ui| {
                    let color = if act.status == "error" {
                        theme.danger
                    } else {
                        theme.success
                    };
                    status_chip(ui, theme, &act.kind, color);
                    ui.label(RichText::new(&act.summary).color(theme.text_primary));
                });
            }
        }
    });
}

fn card_frame(ui: &mut Ui, theme: &QletTheme, add_contents: impl FnOnce(&mut Ui)) {
    crate::components::card_frame(theme).show(ui, add_contents);
}

fn render_upload_center(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    let is_hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let is_busy = state.staging_busy || state.upload_busy;
    let drop_border = if is_hovering || is_busy {
        theme.accent
    } else {
        theme.border_subtle
    };

    // Drop zone
    Frame::new()
        .fill(theme.surface_1)
        .stroke(Stroke::new(if is_hovering { 2.0_f32 } else { 1.0_f32 }, drop_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_upload_illustration(
                    ui,
                    theme,
                    68.0,
                    is_busy || is_hovering,
                    state.settings.reduced_motion,
                );
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    let heading = if state.staging_busy {
                        "Extracting & Staging Files Safely..."
                    } else if state.upload_busy {
                        "Committing & Pushing to GitHub..."
                    } else if is_hovering {
                        "Release to Stage & Inspect Files"
                    } else {
                        "Drop Project Folder, ZIP Archive, or Files Here"
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(16.0)
                            .strong()
                            .color(if is_hovering || is_busy {
                                theme.accent
                            } else {
                                theme.text_primary
                            }),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "ZIP archives are extracted into a secure staging directory with ZIP Slip and archive-bomb protection.",
                        )
                        .size(12.5)
                        .color(theme.text_secondary),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, theme, "Browse Folder").clicked() {
                            actions.push(UiAction::PickUploadFolder);
                        }
                        if secondary_button(ui, theme, "Browse ZIP Archive").clicked() {
                            actions.push(UiAction::PickUploadZip);
                        }
                        if secondary_button(ui, theme, "Browse Files").clicked() {
                            actions.push(UiAction::PickUploadFiles);
                        }
                        if !state.staged_items.is_empty()
                            && danger_button(ui, theme, "Clear Queue").clicked()
                        {
                            state.pending_confirm = Some(ConfirmAction::ClearStagedUpload);
                        }
                    });
                });
            });
        });

    ui.add_space(12.0);

    if state.staged_items.is_empty() {
        card_frame(ui, theme, |ui| {
            ui.label(
                RichText::new("Upload Queue Empty")
                    .size(14.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Drag and drop or browse a folder/ZIP archive to inspect files, proposed exclusions, and security preflight.",
                )
                .color(theme.text_muted),
            );
        });
        return;
    }

    let included: Vec<_> = state.staged_items.iter().filter(|i| !i.excluded).collect();
    let excluded: Vec<_> = state.staged_items.iter().filter(|i| i.excluded).collect();
    let total_bytes: u64 = included.iter().map(|i| i.size_bytes).sum();
    let dup_count = included
        .iter()
        .filter(|i| i.is_duplicate_of.is_some())
        .count();

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.horizontal(|ui| {
                card_title(ui, theme, "Staged Files");
                status_chip(
                    ui,
                    theme,
                    &format!("{} included ({})", included.len(), format_bytes(total_bytes)),
                    theme.success,
                );
                status_chip(
                    ui,
                    theme,
                    &format!("{} excluded", excluded.len()),
                    theme.warning,
                );
                if dup_count > 0 {
                    status_chip(ui, theme, &format!("{dup_count} duplicates"), theme.info);
                }
            });
            ui.add_space(6.0);
            ui.checkbox(
                &mut state.show_excluded_items,
                "Show proposed exclusions (never silently omitted)",
            );
            ui.add_space(6.0);

            ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for item in &state.staged_items {
                    if item.excluded && !state.show_excluded_items {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        if item.excluded {
                            status_chip(ui, theme, "EXCLUDED", theme.warning);
                        } else {
                            status_chip(
                                ui,
                                theme,
                                item.scan_status.label(),
                                match item.scan_status {
                                    ScanStatus::Clean => theme.success,
                                    ScanStatus::Suspicious => theme.warning,
                                    ScanStatus::Malicious => theme.danger,
                                    _ => theme.text_muted,
                                },
                            );
                        }
                        ui.label(
                            RichText::new(&item.relative_path)
                                .monospace()
                                .size(12.0)
                                .color(theme.text_primary),
                        );
                        ui.label(
                            RichText::new(format_bytes(item.size_bytes))
                                .monospace()
                                .size(11.5)
                                .color(theme.text_muted),
                        );
                        if let Some(reason) = &item.exclusion_reason {
                            ui.label(RichText::new(reason).size(11.0).color(theme.warning));
                        }
                        if let Some(dup) = &item.is_duplicate_of {
                            ui.label(
                                RichText::new(format!("dup of {dup}"))
                                    .size(11.0)
                                    .color(theme.info),
                            );
                        }
                    });
                }
            });
        });

        card_frame(&mut cols[1], theme, |ui| {
            card_title(ui, theme, "Destination & Preflight");
            ui.add_space(8.0);

            ui.checkbox(
                &mut state.upload_create_new_repo,
                "Create a new GitHub repository and upload in one flow",
            );

            if state.upload_create_new_repo {
                ui.horizontal(|ui| {
                    ui.label("New Repo Name:");
                    ui.text_edit_singleline(&mut state.upload_new_repo_name);
                });
                ui.checkbox(&mut state.upload_new_repo_private, "Private repository");
            } else if state.repositories.is_empty() {
                ui.label(
                    RichText::new("No repositories loaded. Sync GitHub or enable 'Create a new GitHub repository'.")
                        .color(theme.warning),
                );
            } else {
                let selected_label = state
                    .repositories
                    .get(state.upload_repo_idx)
                    .map(|r| r.full_name.clone())
                    .unwrap_or_else(|| "Select repository".to_string());
                egui::ComboBox::from_label("Destination Repository")
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for (idx, repo) in state.repositories.iter().enumerate() {
                            ui.selectable_value(
                                &mut state.upload_repo_idx,
                                idx,
                                &repo.full_name,
                            );
                        }
                    });
            }

            ui.horizontal(|ui| {
                ui.label("Branch:");
                ui.text_edit_singleline(&mut state.upload_branch);
            });

            ui.horizontal(|ui| {
                ui.label("Commit Message:");
                ui.text_edit_singleline(&mut state.upload_commit_msg);
                if secondary_button(ui, theme, "Suggest").clicked() {
                    actions.push(UiAction::SuggestCommitMessage { for_upload: true });
                }
            });

            egui::ComboBox::from_label("Conflict Policy")
                .selected_text(format!("{:?}", state.settings.default_conflict_policy))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut state.settings.default_conflict_policy,
                        ConflictPolicy::Overwrite,
                        "Overwrite",
                    );
                    ui.selectable_value(
                        &mut state.settings.default_conflict_policy,
                        ConflictPolicy::Skip,
                        "Skip Existing",
                    );
                    ui.selectable_value(
                        &mut state.settings.default_conflict_policy,
                        ConflictPolicy::KeepBoth,
                        "Keep Both",
                    );
                });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, theme, "Run Security Preflight").clicked() {
                    actions.push(UiAction::RunUploadSecurityPreflight);
                }

                let has_target = (state.upload_create_new_repo
                    && !state.upload_new_repo_name.trim().is_empty())
                    || state.repositories.get(state.upload_repo_idx).is_some();

                let push_label = if state.upload_busy {
                    "Queue Upload"
                } else {
                    "Commit & Push to GitHub"
                };

                if ui
                    .add_enabled_ui(has_target, |ui| primary_button(ui, theme, push_label))
                    .inner
                    .clicked()
                {
                    let (repo_full_name, create_new_repo) = if state.upload_create_new_repo {
                        (
                            state.upload_new_repo_name.trim().to_string(),
                            Some(CreateRepoRequest {
                                owner: None,
                                name: state.upload_new_repo_name.trim().to_string(),
                                description: Some("Published with QletManage".to_string()),
                                private: state.upload_new_repo_private,
                                auto_init: false,
                                gitignore_template: None,
                                license_template: None,
                                default_branch: Some(state.upload_branch.trim().to_string()),
                            }),
                        )
                    } else {
                        (
                            state.repositories[state.upload_repo_idx].full_name.clone(),
                            None,
                        )
                    };

                    actions.push(UiAction::StartUploadAndPush {
                        repo_full_name,
                        branch: state.upload_branch.trim().to_string(),
                        commit_message: state.upload_commit_msg.trim().to_string(),
                        conflict_policy: state.settings.default_conflict_policy,
                        create_new_repo,
                    });
                }

                if !state.upload_queue.is_empty() {
                    status_chip(
                        ui,
                        theme,
                        &format!("Queued: {}", state.upload_queue.len()),
                        theme.info,
                    );
                    if secondary_button(ui, theme, "Clear Queue").clicked() {
                        actions.push(UiAction::ClearUploadQueue);
                    }
                }
            });

            if let Some(job) = &state.active_upload_job {
                ui.add_space(10.0);
                let frac = if job.total_files > 0 {
                    job.processed_files as f32 / job.total_files as f32
                } else {
                    0.0
                };
                progress_bar(
                    ui,
                    theme,
                    frac,
                    &format!("{:?} ({}/{})", job.state, job.processed_files, job.total_files),
                );
                if let Some(sha) = &job.commit_sha {
                    ui.label(
                        RichText::new(format!("Verified Remote Commit: {sha}"))
                            .monospace()
                            .color(theme.success),
                    );
                }
                if let Some(err) = &job.error_message {
                    ui.label(RichText::new(err).color(theme.danger));
                }
            }
        });
    });
}

fn render_repositories(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal_wrapped(|ui| {
        if tab_button(ui, theme, "My Repositories", state.repos_tab == 0).clicked() {
            state.repos_tab = 0;
        }
        if tab_button(ui, theme, "Explore GitHub", state.repos_tab == 1).clicked() {
            state.repos_tab = 1;
        }
        if tab_button(ui, theme, "GitHub Profile", state.repos_tab == 2).clicked() {
            state.repos_tab = 2;
            if state.gh_profile.login.is_empty() && !state.gh_profile_loading {
                actions.push(UiAction::RefreshGitHubProfile);
            }
        }
        ui.add_space(6.0);
        if state.repos_tab == 0 {
            if primary_button(ui, theme, "Create Repository").clicked() {
                state.show_create_repo_modal = true;
            }
            if secondary_button(ui, theme, "Refresh").clicked() {
                actions.push(UiAction::RefreshRepositories);
            }

            ui.add_space(6.0);
            if tab_button(ui, theme, "All", state.repo_filter_visibility.is_none()).clicked() {
                state.repo_filter_visibility = None;
            }
            if tab_button(
                ui,
                theme,
                "Public",
                state.repo_filter_visibility == Some(RepoVisibility::Public),
            )
            .clicked()
            {
                state.repo_filter_visibility = Some(RepoVisibility::Public);
            }
            if tab_button(
                ui,
                theme,
                "Private",
                state.repo_filter_visibility == Some(RepoVisibility::Private),
            )
            .clicked()
            {
                state.repo_filter_visibility = Some(RepoVisibility::Private);
            }

            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("repo_sort_combo")
                .selected_text(match state.repo_sort_mode {
                    RepoSortMode::Updated => "Sort: Updated",
                    RepoSortMode::Stars => "Sort: Stars",
                    RepoSortMode::Name => "Sort: Name",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.repo_sort_mode, RepoSortMode::Updated, "Updated");
                    ui.selectable_value(&mut state.repo_sort_mode, RepoSortMode::Stars, "Stars");
                    ui.selectable_value(&mut state.repo_sort_mode, RepoSortMode::Name, "Name");
                });

            if !state.repositories.is_empty() {
                status_chip(
                    ui,
                    theme,
                    &format!("{} repos", state.repositories.len()),
                    theme.info,
                );
            }
            for org in &state.repo_orgs {
                status_chip(ui, theme, &format!("@{org}"), theme.accent);
            }
        }
    });

    ui.add_space(10.0);

    if state.repos_tab == 2 {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let profile_title = if state.gh_profile.login.is_empty() {
                    "GitHub Profile".to_string()
                } else {
                    format!("GitHub Profile: @{}", state.gh_profile.login)
                };
                card_title(ui, theme, &profile_title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, theme, "Refresh Profile").clicked() {
                        actions.push(UiAction::RefreshGitHubProfile);
                    }
                    if !state.gh_profile.html_url.is_empty()
                        && secondary_button(ui, theme, "Open on GitHub").clicked()
                    {
                        actions.push(UiAction::OpenUrl(state.gh_profile.html_url.clone()));
                    }
                });
            });
            ui.add_space(6.0);
            if state.gh_profile_loading {
                ui.horizontal(|ui| {
                    draw_spinner_arc(ui, theme, 16.0, state.settings.reduced_motion);
                    ui.label(RichText::new("Loading profile...").color(theme.info));
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    status_chip(ui, theme, &format!("Public Repos: {}", state.gh_profile.public_repos), theme.info);
                    status_chip(ui, theme, &format!("Private Repos: {}", state.gh_profile.private_repos), theme.warning);
                    status_chip(ui, theme, &format!("Followers: {}", state.gh_profile.followers), theme.accent);
                    status_chip(ui, theme, &format!("Following: {}", state.gh_profile.following), theme.success);
                });
                ui.add_space(10.0);
                let field_w = (ui.available_width() - 120.0).clamp(180.0, 460.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Name:").color(theme.text_secondary));
                    styled_text_input(ui, theme, &mut state.gh_profile.name, "Display name", false, field_w);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Bio:").color(theme.text_secondary));
                    styled_text_input(ui, theme, &mut state.gh_profile.bio, "Short bio", false, field_w);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Company:").color(theme.text_secondary));
                    styled_text_input(ui, theme, &mut state.gh_profile.company, "Company / org", false, field_w);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Location:").color(theme.text_secondary));
                    styled_text_input(ui, theme, &mut state.gh_profile.location, "City / Country", false, field_w);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Website:").color(theme.text_secondary));
                    styled_text_input(ui, theme, &mut state.gh_profile.blog, "https://...", false, field_w);
                });
                ui.add_space(8.0);
                if primary_button(
                    ui,
                    theme,
                    if state.gh_profile_saving { "Saving..." } else { "Save GitHub Profile" },
                )
                .clicked()
                    && !state.gh_profile_saving
                {
                    actions.push(UiAction::UpdateGitHubProfile {
                        name: state.gh_profile.name.clone(),
                        bio: state.gh_profile.bio.clone(),
                        company: state.gh_profile.company.clone(),
                        location: state.gh_profile.location.clone(),
                        blog: state.gh_profile.blog.clone(),
                    });
                }
            }
        });
    } else if state.repos_tab == 1 {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "Search Any Public GitHub Repository or User");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let w = (ui.available_width() - 170.0).clamp(180.0, 460.0);
                let resp = styled_text_input(
                    ui,
                    theme,
                    &mut state.github_explore_query,
                    "e.g. user:torvalds, egui, rust-lang/rust...",
                    false,
                    w,
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (enter || primary_button(ui, theme, "Search GitHub").clicked())
                    && !state.github_explore_query.trim().is_empty()
                {
                    actions.push(UiAction::SearchGitHubRepositories {
                        query: state.github_explore_query.clone(),
                    });
                }
            });
            ui.add_space(8.0);
            if state.github_explore_loading {
                ui.horizontal(|ui| {
                    draw_spinner_arc(ui, theme, 16.0, state.settings.reduced_motion);
                    ui.label(RichText::new("Searching GitHub...").color(theme.info));
                });
            } else if let Some(err) = &state.github_explore_error {
                ui.label(RichText::new(err).color(theme.danger));
            } else if state.github_explore_results.is_empty() {
                ui.label(
                    RichText::new("Enter a repository, topic, or `user:<username>` to search GitHub in real time.")
                        .color(theme.text_muted),
                );
            } else {
                let results = state.github_explore_results.clone();
                let explore_h = if state.selected_repo.is_some() {
                    (ui.available_height() * 0.44).clamp(240.0, 480.0)
                } else {
                    (ui.available_height() - 36.0).max(320.0)
                };
                ScrollArea::vertical()
                    .id_salt("github_explore_scroll")
                    .max_height(explore_h)
                    .show(ui, |ui| {
                        for repo in &results {
                            render_repo_row(ui, theme, state, actions, repo, false);
                        }
                    });
            }
        });
    } else if state.repos_loading {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                draw_spinner_arc(ui, theme, 18.0, state.settings.reduced_motion);
                status_chip(ui, theme, "Loading repositories from GitHub...", theme.info);
            });
        });
    } else if let Some(err) = &state.repos_error {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "Repository Sync Error");
            ui.add_space(4.0);
            ui.label(RichText::new(err).color(theme.danger));
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, theme, "Retry").clicked() {
                    actions.push(UiAction::RefreshRepositories);
                }
                if primary_button(ui, theme, "Import from Git / gh CLI").clicked() {
                    actions.push(UiAction::ImportGitHubTokenFromCli);
                }
                if secondary_button(ui, theme, "Open Settings").clicked() {
                    actions.push(UiAction::Navigate(NavSection::Settings));
                }
            });
        });
    } else if state.repositories.is_empty() {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(acc) = state.active_account().cloned() {
                card_title(ui, theme, "No Accessible Repositories Found");
                ui.add_space(4.0);
                let scopes_label = if acc.scopes.is_empty() {
                    "Fine-grained PAT or no classic OAuth scopes".to_string()
                } else {
                    acc.scopes.join(", ")
                };
                ui.label(
                    RichText::new(format!(
                        "Signed in as @{}, but GitHub returned 0 repositories (scopes: {scopes_label}).",
                        acc.username
                    ))
                    .color(theme.text_secondary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("If your account has repositories, your token may lack repository permissions (grant `repo` scope for classic PATs, or Repository access -> All/Selected repositories with Metadata & Contents for fine-grained PATs).")
                        .size(12.0)
                        .color(theme.text_muted),
                );
                ui.add_space(8.0);
                if secondary_button(ui, theme, "Open Settings").clicked() {
                    actions.push(UiAction::Navigate(NavSection::Settings));
                }
            } else {
                card_title(ui, theme, "No Repositories Loaded");
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Connect a GitHub account in Settings or create a new repository.")
                        .color(theme.text_secondary),
                );
            }
        });
    } else {
        let query = state.global_search.to_lowercase();
        let mut list: Vec<_> = state
            .repositories
            .iter()
            .filter(|r| {
                let vis_ok = state
                    .repo_filter_visibility
                    .is_none_or(|v| r.visibility == v);
                let q_ok = query.is_empty()
                    || r.full_name.to_lowercase().contains(&query)
                    || r.description
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query);
                vis_ok && q_ok
            })
            .cloned()
            .collect();

        match state.repo_sort_mode {
            RepoSortMode::Updated => list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
            RepoSortMode::Stars => list.sort_by(|a, b| b.stargazers_count.cmp(&a.stargazers_count)),
            RepoSortMode::Name => {
                list.sort_by(|a, b| a.full_name.to_lowercase().cmp(&b.full_name.to_lowercase()))
            }
        }

        let list_max_h = if state.selected_repo.is_some() {
            (ui.available_height() * 0.46).clamp(240.0, 480.0)
        } else {
            (ui.available_height() - 36.0).max(340.0)
        };
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("repos_list_scroll")
                .max_height(list_max_h)
                .show(ui, |ui| {
                    for repo in &list {
                        render_repo_row(ui, theme, state, actions, repo, true);
                    }
                });
        });
    }

    if let Some(repo) = state.selected_repo.clone() {
        ui.add_space(10.0);
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                card_title(ui, theme, &format!("Repository Inspector: {}", repo.full_name));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, theme, "Close").clicked() {
                        state.selected_repo = None;
                    }
                    let toggle_label = if repo.visibility == RepoVisibility::Private {
                        "Make Public"
                    } else {
                        "Make Private"
                    };
                    if secondary_button(ui, theme, toggle_label).clicked() {
                        actions.push(UiAction::UpdateRepository {
                            owner: repo.owner.clone(),
                            repo: repo.name.clone(),
                            description: None,
                            private: Some(repo.visibility != RepoVisibility::Private),
                        });
                    }
                    if secondary_button(ui, theme, "Copy SSH").clicked() {
                        ui.ctx().copy_text(repo.ssh_url.clone());
                    }
                    if secondary_button(ui, theme, "Open on GitHub").clicked() {
                        actions.push(UiAction::OpenUrl(repo.html_url.clone()));
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                status_chip(ui, theme, &format!("Branch: {}", repo.default_branch), theme.info);
                status_chip(ui, theme, &format!("Stars: {}", repo.stargazers_count), theme.accent);
                status_chip(ui, theme, &format!("Forks: {}", repo.forks_count), theme.text_secondary);
                status_chip(ui, theme, &format!("Issues: {}", repo.open_issues_count), theme.warning);
                status_chip(
                    ui,
                    theme,
                    &format!("Updated: {}", repo.updated_at.format("%Y-%m-%d %H:%M")),
                    theme.text_muted,
                );
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 150.0).max(160.0);
                styled_text_input(
                    ui,
                    theme,
                    &mut state.repo_edit_description,
                    "Repository description...",
                    false,
                    w,
                );
                if primary_button(ui, theme, "Save Description").clicked() {
                    actions.push(UiAction::UpdateRepository {
                        owner: repo.owner.clone(),
                        repo: repo.name.clone(),
                        description: Some(state.repo_edit_description.clone()),
                        private: None,
                    });
                }
            });

            ui.add_space(10.0);
            if state.repo_details_loading {
                ui.horizontal(|ui| {
                    draw_spinner_arc(ui, theme, 16.0, state.settings.reduced_motion);
                    ui.label(RichText::new("Loading branches, CI runs & releases...").color(theme.text_secondary));
                });
            } else {
                ui.columns(3, |cols| {
                    elevated_frame(theme).show(&mut cols[0], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new("Branches").strong().color(theme.text_primary));
                        ui.add_space(4.0);
                        if state.repo_branches.is_empty() {
                            ui.label(RichText::new("No branches found.").size(12.0).color(theme.text_muted));
                        } else {
                            for b in state.repo_branches.iter().take(6) {
                                ui.label(RichText::new(format!("• {}", b.name)).monospace().size(12.0));
                            }
                        }
                    });
                    elevated_frame(theme).show(&mut cols[1], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new("CI / Workflow Runs").strong().color(theme.text_primary));
                        ui.add_space(4.0);
                        if state.repo_workflow_runs.is_empty() {
                            ui.label(RichText::new("No workflow runs.").size(12.0).color(theme.text_muted));
                        } else {
                            for r in state.repo_workflow_runs.iter().take(5) {
                                let status_str = r.conclusion.as_deref().unwrap_or(&r.status);
                                ui.horizontal(|ui| {
                                    let col = match status_str {
                                        "success" => theme.success,
                                        "failure" => theme.danger,
                                        _ => theme.info,
                                    };
                                    status_chip(ui, theme, status_str, col);
                                    if link_action_button(ui, theme, &r.name, false).clicked() {
                                        actions.push(UiAction::OpenUrl(r.html_url.clone()));
                                    }
                                });
                            }
                        }
                    });
                    elevated_frame(theme).show(&mut cols[2], |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(RichText::new("Releases").strong().color(theme.text_primary));
                        ui.add_space(4.0);
                        if state.repo_releases.is_empty() {
                            ui.label(RichText::new("No releases published.").size(12.0).color(theme.text_muted));
                        } else {
                            for rel in state.repo_releases.iter().take(5) {
                                let lbl = rel.name.as_deref().unwrap_or(&rel.tag_name);
                                if link_action_button(ui, theme, &format!("{} ({})", rel.tag_name, lbl), true).clicked() {
                                    actions.push(UiAction::OpenUrl(rel.html_url.clone()));
                                }
                            }
                        }
                    });
                });
            }

            ui.add_space(12.0);
            elevated_frame(theme).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    card_title(ui, theme, "GitHub Files & Live Editor");
                    status_chip(ui, theme, &format!("Branch: {}", state.editor_branch), theme.info);
                    if !state.editor_dir_path.is_empty() {
                        status_chip(ui, theme, &format!("/{}", state.editor_dir_path), theme.accent);
                        if secondary_button(ui, theme, ".. Up").clicked() {
                            let parent = state
                                .editor_dir_path
                                .rsplit_once('/')
                                .map(|(p, _)| p.to_string())
                                .unwrap_or_default();
                            actions.push(UiAction::LoadRepoContents {
                                owner: repo.owner.clone(),
                                repo: repo.name.clone(),
                                path: parent,
                                branch: state.editor_branch.clone(),
                            });
                        }
                    }
                    if secondary_button(ui, theme, "Reload").clicked() {
                        actions.push(UiAction::LoadRepoContents {
                            owner: repo.owner.clone(),
                            repo: repo.name.clone(),
                            path: state.editor_dir_path.clone(),
                            branch: state.editor_branch.clone(),
                        });
                    }
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let nw = (ui.available_width() - 160.0).clamp(140.0, 320.0);
                    styled_text_input(
                        ui,
                        theme,
                        &mut state.editor_new_file_path,
                        "New file path (e.g. docs/notes.md)",
                        false,
                        nw,
                    );
                    if secondary_button(ui, theme, "New File").clicked()
                        && !state.editor_new_file_path.trim().is_empty()
                    {
                        let p = state.editor_new_file_path.trim().trim_start_matches('/').to_string();
                        state.editor_file_path = Some(p.clone());
                        state.editor_file_sha = None;
                        state.editor_file_content.clear();
                        state.editor_commit_message = format!("Create {p}");
                        state.editor_new_file_path.clear();
                    }
                });

                ui.add_space(6.0);
                if state.editor_loading {
                    ui.horizontal(|ui| {
                        draw_spinner_arc(ui, theme, 16.0, state.settings.reduced_motion);
                        ui.label(RichText::new("Loading repository files...").color(theme.info));
                    });
                } else {
                    ScrollArea::horizontal()
                        .id_salt("repo_files_strip")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for entry in &state.editor_entries {
                                    let lbl = if entry.is_dir {
                                        format!("[DIR] {}", entry.name)
                                    } else {
                                        entry.name.clone()
                                    };
                                    if secondary_button(ui, theme, &lbl).clicked() {
                                        if entry.is_dir {
                                            actions.push(UiAction::LoadRepoContents {
                                                owner: repo.owner.clone(),
                                                repo: repo.name.clone(),
                                                path: entry.path.clone(),
                                                branch: state.editor_branch.clone(),
                                            });
                                        } else {
                                            actions.push(UiAction::OpenRepoFile {
                                                owner: repo.owner.clone(),
                                                repo: repo.name.clone(),
                                                path: entry.path.clone(),
                                                branch: state.editor_branch.clone(),
                                            });
                                        }
                                    }
                                }
                            });
                        });
                }

                if let Some(file_path) = state.editor_file_path.clone() {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        status_chip(ui, theme, &file_path, theme.accent);
                        let cw = (ui.available_width() - 340.0).clamp(160.0, 360.0);
                        styled_text_input(
                            ui,
                            theme,
                            &mut state.editor_commit_message,
                            "Commit message...",
                            false,
                            cw,
                        );
                        if primary_button(
                            ui,
                            theme,
                            if state.editor_saving { "Saving..." } else { "Save & Commit to GitHub" },
                        )
                        .clicked()
                            && !state.editor_saving
                        {
                            actions.push(UiAction::SaveRepoFile {
                                owner: repo.owner.clone(),
                                repo: repo.name.clone(),
                                path: file_path.clone(),
                                branch: state.editor_branch.clone(),
                                message: state.editor_commit_message.clone(),
                                content: state.editor_file_content.clone(),
                                sha: state.editor_file_sha.clone(),
                            });
                        }
                        if let Some(sha) = state.editor_file_sha.clone() {
                            if danger_button(ui, theme, "Delete File").clicked() {
                                state.pending_confirm = Some(ConfirmAction::DeleteRepoFile {
                                    owner: repo.owner.clone(),
                                    repo: repo.name.clone(),
                                    path: file_path,
                                    branch: state.editor_branch.clone(),
                                    message: state.editor_commit_message.clone(),
                                    sha,
                                });
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ScrollArea::both()
                        .id_salt("repo_file_editor_scroll")
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut state.editor_file_content)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_rows(12)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                }
            });
        });
    }
}

fn render_git_changes(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, theme, "Open Local Git Repo").clicked() {
            actions.push(UiAction::PickGitRepoFolder);
        }
        if state.active_git_repo_path.is_some() {
            if secondary_button(ui, theme, "Open Folder").clicked() {
                if let Some(p) = &state.active_git_repo_path {
                    actions.push(UiAction::OpenInExplorer(p.clone()));
                }
            }
            if secondary_button(ui, theme, "Refresh").clicked() {
                actions.push(UiAction::RefreshGitStatus);
            }
            if secondary_button(ui, theme, "Stage All").clicked() {
                actions.push(UiAction::StageAllGitFiles);
            }
            if secondary_button(ui, theme, "Fetch").clicked() {
                actions.push(UiAction::FetchGitRemote);
            }
            if secondary_button(ui, theme, "Pull").clicked() {
                actions.push(UiAction::PullGitRemote);
            }
            if primary_button(ui, theme, "Push").clicked() {
                state.pending_confirm = Some(ConfirmAction::PushGitRemote);
            }
        }
    });

    ui.add_space(10.0);

    let Some(repo_path) = &state.active_git_repo_path else {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "No Local Git Repository Selected");
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Open a local folder or clone a repository from the Repositories screen.",
                )
                .color(theme.text_secondary),
            );
        });
        return;
    };

    ui.label(
        RichText::new(format!("Active Repo: {}", repo_path.display()))
            .monospace()
            .color(theme.text_secondary),
    );
    ui.add_space(8.0);

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(410.0);
            card_title(ui, theme, "Working Tree & Staged Changes");
            ui.add_space(6.0);
            if state.git_statuses.is_empty() {
                ui.label(RichText::new("Working tree clean.").color(theme.success));
            } else {
                ScrollArea::both()
                    .id_salt("git_status_scroll")
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for st in &state.git_statuses {
                            ui.push_id((&st.path, st.staged), |ui| {
                                ui.horizontal(|ui| {
                                    status_chip(
                                        ui,
                                        theme,
                                        if st.staged { "STAGED" } else { "UNSTAGED" },
                                        if st.staged {
                                            theme.success
                                        } else {
                                            theme.warning
                                        },
                                    );
                                    if st.staged {
                                        if secondary_button(ui, theme, "Unstage").clicked() {
                                            actions.push(UiAction::UnstageGitFile {
                                                path: st.path.clone(),
                                            });
                                        }
                                    } else if secondary_button(ui, theme, "Stage").clicked() {
                                        actions.push(UiAction::StageGitFile {
                                            path: st.path.clone(),
                                        });
                                    }
                                    ui.label(RichText::new(&st.path).monospace().size(12.0));
                                });
                            });
                        }
                    });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Commit Message:");
                if secondary_button(ui, theme, "Suggest").clicked() {
                    actions.push(UiAction::SuggestCommitMessage { for_upload: false });
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut state.git_commit_message)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            if primary_button(ui, theme, "Commit Staged Changes").clicked() {
                actions.push(UiAction::CommitGitChanges {
                    message: state.git_commit_message.clone(),
                });
            }
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(410.0);
            ui.horizontal(|ui| {
                card_title(ui, theme, "Diff Preview");
                ui.add_space(12.0);
                if tab_button(ui, theme, "Unstaged", !state.git_diff_staged).clicked() {
                    state.git_diff_staged = false;
                    actions.push(UiAction::ToggleGitDiffStaged(false));
                }
                if tab_button(ui, theme, "Staged", state.git_diff_staged).clicked() {
                    state.git_diff_staged = true;
                    actions.push(UiAction::ToggleGitDiffStaged(true));
                }
            });
            ui.add_space(6.0);
            ScrollArea::both()
                .id_salt("git_diff_scroll")
                .max_height(340.0)
                .show(ui, |ui| {
                    if state.git_diff_text.is_empty() {
                        ui.label(RichText::new("No diff output.").color(theme.text_muted));
                    } else {
                        for line in state.git_diff_text.lines() {
                            let color = if line.starts_with('+') && !line.starts_with("+++") {
                                theme.success
                            } else if line.starts_with('-') && !line.starts_with("---") {
                                theme.danger
                            } else if line.starts_with("@@") {
                                theme.info
                            } else {
                                theme.text_secondary
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(line).monospace().size(11.5).color(color),
                                )
                                .extend(),
                            );
                        }
                    }
                });
        });
    });
}

fn render_branches_history(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    if state.active_git_repo_path.is_none() {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "No Active Repository");
            ui.add_space(4.0);
            ui.label(
                RichText::new("Open a local Git repository in Git Changes first.")
                    .color(theme.text_secondary),
            );
            ui.add_space(8.0);
            if primary_button(ui, theme, "Open Local Git Repo").clicked() {
                actions.push(UiAction::PickGitRepoFolder);
            }
        });
        return;
    }

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(380.0);
            card_title(ui, theme, "Branches");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let input_w = (ui.available_width() - 165.0).clamp(110.0, 260.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.new_branch_name)
                        .desired_width(input_w)
                        .hint_text("new-branch-name"),
                );
                if primary_button(ui, theme, "Create & Checkout").clicked()
                    && !state.new_branch_name.trim().is_empty()
                {
                    actions.push(UiAction::CreateGitBranch {
                        name: state.new_branch_name.trim().to_string(),
                    });
                }
            });
            ui.add_space(8.0);
            ScrollArea::vertical()
                .id_salt("git_branches_scroll")
                .max_height(280.0)
                .show(ui, |ui| {
                    for b in &state.git_branches {
                        ui.push_id(&b.name, |ui| {
                            ui.horizontal(|ui| {
                                if b.is_head {
                                    status_chip(ui, theme, "HEAD", theme.accent);
                                }
                                ui.label(RichText::new(&b.name).monospace());
                                if !b.is_head
                                    && !b.is_remote
                                    && secondary_button(ui, theme, "Checkout").clicked()
                                {
                                    actions.push(UiAction::CheckoutGitBranch {
                                        name: b.name.clone(),
                                    });
                                }
                            });
                        });
                    }
                });
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(380.0);
            card_title(ui, theme, "Commit History");
            ui.add_space(6.0);
            if let Some(verified) = &state.verified_remote_commit {
                status_chip(
                    ui,
                    theme,
                    &format!("Verified on GitHub: {verified}"),
                    theme.success,
                );
                ui.add_space(6.0);
            }
            ScrollArea::both()
                .id_salt("git_commits_scroll")
                .max_height(320.0)
                .show(ui, |ui| {
                    for c in &state.git_commits {
                        ui.push_id(&c.sha, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&c.short_sha).monospace().color(theme.accent));
                                if secondary_button(ui, theme, "Copy SHA").clicked() {
                                    ui.ctx().copy_text(c.sha.clone());
                                }
                                if secondary_button(ui, theme, "Verify Remote").clicked() {
                                    actions.push(UiAction::VerifyRemoteCommit { sha: c.sha.clone() });
                                }
                                ui.label(&c.message);
                            });
                        });
                    }
                });
        });
    });
}

fn render_security_center(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal_wrapped(|ui| {
        if let Some(staging) = &state.staging_root {
            if primary_button(ui, theme, "Scan Staged Upload").clicked() {
                actions.push(UiAction::RunLocalSecurityScan {
                    path: staging.clone(),
                });
            }
        }
        if let Some(git_repo) = &state.active_git_repo_path {
            if secondary_button(ui, theme, "Scan Active Git Repo").clicked() {
                actions.push(UiAction::RunLocalSecurityScan {
                    path: git_repo.clone(),
                });
            }
        }
        if secondary_button(ui, theme, "Export Markdown Report").clicked() {
            actions.push(UiAction::ExportSecurityReport);
        }
        if state.security_busy {
            draw_spinner_arc(ui, theme, 18.0, state.settings.reduced_motion);
            ui.label(RichText::new("Scanning files...").color(theme.accent));
        }
    });

    ui.add_space(10.0);

    card_frame(ui, theme, |ui| {
        ui.set_min_width(ui.available_width());
        card_title(ui, theme, "Local Secret & Preflight Findings");
        ui.add_space(6.0);
        if state.security_findings.is_empty() {
            ui.label(
                RichText::new(
                    "No findings recorded yet. Run a scan on a staged upload or local repository.",
                )
                .color(theme.text_muted),
            );
        } else {
            ScrollArea::vertical()
                .id_salt("security_findings_scroll")
                .max_height(240.0)
                .show(ui, |ui| {
                    for (idx, f) in state.security_findings.iter().enumerate() {
                        ui.push_id(idx, |ui| {
                            ui.horizontal(|ui| {
                        let col = match f.severity {
                            Severity::Critical | Severity::High => theme.danger,
                            Severity::Medium => theme.warning,
                            _ => theme.info,
                        };
                        status_chip(ui, theme, f.severity.label(), col);
                        ui.label(RichText::new(&f.title).strong().color(theme.text_primary));
                        ui.label(
                            RichText::new(&f.file_path)
                                .monospace()
                                .size(12.0)
                                .color(theme.text_secondary),
                        );
                        if let Some(sha) = &f.sha256 {
                            if secondary_button(ui, theme, "VT Hash Lookup").clicked() {
                                actions.push(UiAction::RunVirusTotalHashLookup {
                                    sha256: sha.clone(),
                                    file_path: f.file_path.clone(),
                                });
                            }
                            if state.settings.allow_vt_file_upload_with_prompt
                                && secondary_button(ui, theme, "Submit File...").clicked()
                            {
                                let has_secrets = state.security_findings.iter().any(|other| {
                                    other.file_path == f.file_path
                                        && other.source == "Local Secret Scanner"
                                });
                                let resolved = state
                                    .staging_root
                                    .as_ref()
                                    .map(|r| r.join(&f.file_path))
                                    .filter(|p| p.exists())
                                    .or_else(|| {
                                        state
                                            .active_git_repo_path
                                            .as_ref()
                                            .map(|r| r.join(&f.file_path))
                                            .filter(|p| p.exists())
                                    })
                                    .unwrap_or_else(|| PathBuf::from(&f.file_path));
                                state.vt_consent_checked = false;
                                state.pending_vt_upload = Some((resolved, has_secrets));
                            }
                        }
                    });
                    if let Some(excerpt) = &f.redacted_excerpt {
                        ui.label(
                            RichText::new(format!("  Excerpt: {excerpt}"))
                                .monospace()
                                .size(11.0)
                                .color(theme.text_muted),
                        );
                    }
                    ui.label(
                        RichText::new(format!("  Next: {}", f.next_action))
                            .size(11.5)
                            .color(theme.text_secondary),
                    );
                    ui.add_space(4.0);
                        });
                    }
                });
        }
    });

    ui.add_space(10.0);

    card_frame(ui, theme, |ui| {
        card_title(ui, theme, "VirusTotal Hash & Submission Verdicts");
        ui.label(
            RichText::new(
                "Privacy rule: QletManage always performs SHA-256 hash lookups first and never uploads file contents automatically.",
            )
            .size(11.5)
            .color(theme.text_secondary),
        );
        ui.add_space(6.0);
        if state.vt_verdicts.is_empty() {
            ui.label(RichText::new("No VirusTotal lookups run yet.").color(theme.text_muted));
        } else {
            for v in &state.vt_verdicts {
                ui.horizontal(|ui| {
                    let col = match v.status {
                        ScanStatus::Clean => theme.success,
                        ScanStatus::Suspicious => theme.warning,
                        ScanStatus::Malicious => theme.danger,
                        _ => theme.info,
                    };
                    status_chip(ui, theme, v.status.label(), col);
                    ui.label(RichText::new(&v.sha256[..16.min(v.sha256.len())]).monospace());
                    ui.label(&v.message);
                });
            }
        }
    });
}

fn render_project_analyzer(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.horizontal_wrapped(|ui| {
        if primary_button(ui, theme, "Analyze Folder").clicked() {
            actions.push(UiAction::PickAnalyzerFolder);
        }
        if let Some(staging) = &state.staging_root {
            if secondary_button(ui, theme, "Analyze Staged Upload").clicked() {
                actions.push(UiAction::RunProjectAnalysis {
                    path: staging.clone(),
                });
            }
        }
    });

    ui.add_space(10.0);

    if state.analyzer.target_dir.is_empty() {
        card_frame(ui, theme, |ui| {
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "Project Analyzer");
            ui.add_space(4.0);
            ui.label(
                RichText::new("Select a project folder to detect languages, manifests, build artifacts, and generate README / .gitignore drafts.")
                    .color(theme.text_secondary),
            );
        });
        return;
    }

    card_frame(ui, theme, |ui| {
        ui.set_min_width(ui.available_width());
        card_title(
            ui,
            theme,
            &format!("Project: {}", state.analyzer.project_name),
        );
        ui.horizontal_wrapped(|ui| {
            for eco in &state.analyzer.ecosystems {
                status_chip(ui, theme, eco, theme.accent);
            }
            status_chip(
                ui,
                theme,
                &format!(
                    "{} files ({})",
                    state.analyzer.total_files,
                    format_bytes(state.analyzer.total_bytes)
                ),
                theme.info,
            );
        });
    });

    ui.add_space(10.0);

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            card_title(ui, theme, ".gitignore Draft");
            ui.add(
                egui::TextEdit::multiline(&mut state.analyzer.gitignore_draft)
                    .desired_rows(12)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            if primary_button(ui, theme, "Save .gitignore").clicked() {
                let target = PathBuf::from(&state.analyzer.target_dir).join(".gitignore");
                if target.exists() {
                    state.pending_overwrite_file =
                        Some((target, state.analyzer.gitignore_draft.clone()));
                } else {
                    actions.push(UiAction::SaveAnalyzerFile {
                        path: target,
                        content: state.analyzer.gitignore_draft.clone(),
                    });
                }
            }
        });

        card_frame(&mut cols[1], theme, |ui| {
            card_title(ui, theme, "README.md Draft");
            ui.add(
                egui::TextEdit::multiline(&mut state.analyzer.readme_draft)
                    .desired_rows(12)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            if primary_button(ui, theme, "Save README.md").clicked() {
                let target = PathBuf::from(&state.analyzer.target_dir).join("README.md");
                if target.exists() {
                    state.pending_overwrite_file =
                        Some((target, state.analyzer.readme_draft.clone()));
                } else {
                    actions.push(UiAction::SaveAnalyzerFile {
                        path: target,
                        content: state.analyzer.readme_draft.clone(),
                    });
                }
            }
        });
    });
}

fn render_activity(ui: &mut Ui, theme: &QletTheme, state: &UiState) {
    card_frame(ui, theme, |ui| {
        ui.set_min_width(ui.available_width());
        card_title(ui, theme, "Activity History");
        ui.add_space(8.0);
        if state.activities.is_empty() {
            ui.label(RichText::new("No activity recorded yet.").color(theme.text_muted));
        } else {
            for act in &state.activities {
                ui.horizontal_wrapped(|ui| {
                    status_chip(
                        ui,
                        theme,
                        &act.kind,
                        if act.status == "error" {
                            theme.danger
                        } else {
                            theme.success
                        },
                    );
                    ui.label(
                        RichText::new(&act.summary)
                            .strong()
                            .color(theme.text_primary),
                    );
                    ui.label(RichText::new(&act.detail).color(theme.text_secondary));
                });
                ui.add_space(3.0);
            }
        }
    });
}

fn render_automation(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    card_frame(ui, theme, |ui| {
        ui.set_min_width(ui.available_width());
        card_title(ui, theme, "Automation Rules");
        ui.add_space(8.0);
        for rule in &mut state.automation_rules {
            elevated_frame(theme).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    styled_checkbox(ui, theme, &mut rule.enabled, &rule.name);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        status_chip(ui, theme, &rule.trigger, theme.info);
                    });
                });
                ui.add_space(4.0);
                styled_checkbox(
                    ui,
                    theme,
                    &mut rule.run_secret_scan,
                    "Run local secret scan automatically",
                );
                styled_checkbox(
                    ui,
                    theme,
                    &mut rule.run_vt_hash_lookup,
                    "Run VirusTotal hash-first lookup when configured",
                );
                styled_checkbox(
                    ui,
                    theme,
                    &mut rule.auto_generate_gitignore,
                    "Suggest .gitignore for missing ecosystems",
                );
                ui.add_space(8.0);
                if primary_button(ui, theme, "Save Rule").clicked() {
                    actions.push(UiAction::SaveAutomationRule(rule.clone()));
                }
            });
            ui.add_space(8.0);
        }
    });
}

fn render_settings(
    ui: &mut Ui,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.set_min_height(245.0);
            ui.set_min_width(ui.available_width());
            card_title(ui, theme, "GitHub Accounts");
            ui.add_space(4.0);
            ui.label(
                RichText::new("Connect a Personal Access Token (stored in OS keyring).")
                    .size(12.0)
                    .color(theme.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 150.0).max(120.0);
                styled_text_input(
                    ui,
                    theme,
                    &mut state.github_token_input,
                    "ghp_... or github_pat_...",
                    true,
                    w,
                );
                if primary_button(ui, theme, "Connect Token").clicked()
                    && !state.github_token_input.trim().is_empty()
                {
                    actions.push(UiAction::ConnectGitHubToken {
                        token: state.github_token_input.trim().to_string(),
                    });
                    state.github_token_input.clear();
                }
            });
            ui.add_space(6.0);
            if secondary_button(ui, theme, "Import Token from Git / gh CLI").clicked() {
                actions.push(UiAction::ImportGitHubTokenFromCli);
            }
            ui.add_space(10.0);
            if state.accounts.is_empty() {
                ui.label(
                    RichText::new("No GitHub accounts connected yet.")
                        .size(12.5)
                        .color(theme.text_muted),
                );
            } else {
                for acc in &state.accounts {
                    ui.horizontal(|ui| {
                        if acc.is_active {
                            status_chip(ui, theme, "ACTIVE", theme.success);
                        }
                        ui.label(
                            RichText::new(format!("@{}", acc.username))
                                .strong()
                                .color(theme.text_primary),
                        );
                        if !acc.is_active && secondary_button(ui, theme, "Use").clicked() {
                            actions.push(UiAction::SwitchGitHubAccount {
                                account_id: acc.id.clone(),
                            });
                        }
                        if danger_button(ui, theme, "Remove").clicked() {
                            state.pending_confirm = Some(ConfirmAction::RemoveGitHubAccount {
                                account_id: acc.id.clone(),
                                username: acc.username.clone(),
                            });
                        }
                    });
                }
            }

            ui.add_space(12.0);
            elevated_frame(theme).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("How to Get Your GitHub Token")
                        .size(13.0)
                        .strong()
                        .color(theme.accent),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "1. Click 'Open GitHub Token Settings' below.\n2. Choose 'Generate new token (classic)' (or Fine-grained).\n3. Select scopes: repo, read:org (optional: delete_repo).\n4. Copy the ghp_... token, paste above, and click Connect Token.",
                    )
                    .size(11.5)
                    .color(theme.text_secondary),
                );
                ui.add_space(4.0);
                if link_action_button(ui, theme, "Open GitHub Token Settings >", true).clicked() {
                    actions.push(UiAction::OpenUrl(
                        "https://github.com/settings/tokens/new?description=QletManage&scopes=repo,read:org".to_string(),
                    ));
                }
            });

            ui.add_space(8.0);
            elevated_frame(theme).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("How to Get Your VirusTotal API Key")
                        .size(13.0)
                        .strong()
                        .color(theme.info),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "1. Sign in or create a free account at virustotal.com.\n2. Open your Profile -> API Key page using the link below.\n3. Copy your v3 API key, paste it on the right, and click Save VT Key.",
                    )
                    .size(11.5)
                    .color(theme.text_secondary),
                );
                ui.add_space(4.0);
                if link_action_button(ui, theme, "Open VirusTotal API Key Page >", true).clicked() {
                    actions.push(UiAction::OpenUrl(
                        "https://www.virustotal.com/gui/my-apikey".to_string(),
                    ));
                }
            });
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.set_min_height(245.0);
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                card_title(ui, theme, "VirusTotal & Preferences");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.settings.virustotal_configured {
                        status_chip(ui, theme, "CONNECTED", theme.success);
                    } else {
                        status_chip(ui, theme, "NOT CONFIGURED", theme.text_muted);
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Optional VirusTotal v3 key for hash-first reputation checks.")
                    .size(12.0)
                    .color(theme.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let reserve = if state.settings.virustotal_configured {
                    200.0
                } else {
                    140.0
                };
                let w = (ui.available_width() - reserve).max(120.0);
                let hint = if state.settings.virustotal_configured {
                    "API key saved in OS keyring (paste to replace)"
                } else {
                    "VirusTotal v3 API Key"
                };
                styled_text_input(ui, theme, &mut state.vt_key_input, hint, true, w);
                if primary_button(ui, theme, "Save VT Key").clicked()
                    && !state.vt_key_input.trim().is_empty()
                {
                    actions.push(UiAction::SaveVirusTotalKey {
                        api_key: state.vt_key_input.trim().to_string(),
                    });
                    state.vt_key_input.clear();
                }
                if state.settings.virustotal_configured
                    && danger_button(ui, theme, "Clear").clicked()
                {
                    actions.push(UiAction::DeleteVirusTotalKey);
                }
            });
            ui.add_space(10.0);
            let prev_appearance = state.settings.appearance_mode;
            let prev_palette = state.settings.theme_palette;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("appearance_combo")
                    .selected_text(state.settings.appearance_mode.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut state.settings.appearance_mode,
                            AppearanceMode::System,
                            AppearanceMode::System.label(),
                        );
                        ui.selectable_value(
                            &mut state.settings.appearance_mode,
                            AppearanceMode::Dark,
                            AppearanceMode::Dark.label(),
                        );
                        ui.selectable_value(
                            &mut state.settings.appearance_mode,
                            AppearanceMode::Light,
                            AppearanceMode::Light.label(),
                        );
                    });
                ui.label(RichText::new("Appearance").color(theme.text_secondary));
                ui.add_space(10.0);
                egui::ComboBox::from_id_salt("palette_combo")
                    .selected_text(state.settings.theme_palette.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut state.settings.theme_palette,
                            ThemePalette::Warm,
                            ThemePalette::Warm.label(),
                        );
                        ui.selectable_value(
                            &mut state.settings.theme_palette,
                            ThemePalette::HighContrast,
                            ThemePalette::HighContrast.label(),
                        );
                        ui.selectable_value(
                            &mut state.settings.theme_palette,
                            ThemePalette::Slate,
                            ThemePalette::Slate.label(),
                        );
                        ui.selectable_value(
                            &mut state.settings.theme_palette,
                            ThemePalette::Forest,
                            ThemePalette::Forest.label(),
                        );
                    });
                ui.label(RichText::new("Color Theme").color(theme.text_secondary));
            });
            if state.settings.appearance_mode != prev_appearance
                || state.settings.theme_palette != prev_palette
            {
                actions.push(UiAction::SaveSettings(state.settings.clone()));
            }

            let prev_startup = state.settings.launch_at_startup;
            styled_checkbox(
                ui,
                theme,
                &mut state.settings.launch_at_startup,
                "Launch QletManage on system startup",
            );
            if state.settings.launch_at_startup != prev_startup {
                actions.push(UiAction::SetAutoStartup(state.settings.launch_at_startup));
            }

            let prev_tray = state.settings.minimize_to_tray;
            ui.horizontal_wrapped(|ui| {
                styled_checkbox(
                    ui,
                    theme,
                    &mut state.settings.minimize_to_tray,
                    "Hide to system tray (hidden icons) on close",
                );
                if secondary_button(ui, theme, "Hide to Tray").clicked() {
                    actions.push(UiAction::HideToTray);
                }
            });
            if state.settings.minimize_to_tray != prev_tray {
                actions.push(UiAction::SaveSettings(state.settings.clone()));
            }

            let prev_motion = state.settings.reduced_motion;
            styled_checkbox(
                ui,
                theme,
                &mut state.settings.reduced_motion,
                "Reduced motion",
            );
            if state.settings.reduced_motion != prev_motion {
                actions.push(UiAction::SaveSettings(state.settings.clone()));
            }

            ui.label(
                RichText::new("Staging Directory:")
                    .size(12.5)
                    .color(theme.text_secondary),
            );
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 110.0).max(140.0);
                styled_text_input(
                    ui,
                    theme,
                    &mut state.staging_dir_input,
                    "Staging folder path",
                    false,
                    w,
                );
                if secondary_button(ui, theme, "Browse...").clicked() {
                    actions.push(UiAction::PickStagingFolder);
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Max File Size (MB):").color(theme.text_secondary));
                ui.add(egui::DragValue::new(&mut state.settings.max_file_size_mb).range(1..=200));
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, theme, "Save Settings").clicked() {
                    state.settings.staging_dir = PathBuf::from(state.staging_dir_input.trim());
                    actions.push(UiAction::SaveSettings(state.settings.clone()));
                }
                if secondary_button(ui, theme, "Check for Updates").clicked() {
                    actions.push(UiAction::CheckForUpdates);
                }
                if secondary_button(ui, theme, "First-Run Wizard").clicked() {
                    state.show_onboarding_modal = true;
                }
                if danger_button(ui, theme, "Uninstall...").clicked() {
                    state.uninstall_remove_all_data = false;
                    state.uninstall_confirm_text.clear();
                    state.show_uninstall_modal = true;
                }
            });
            if let Some(upd) = &state.update_status_text {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(upd).color(theme.info));
                    if let Some(url) = &state.update_release_url {
                        if link_action_button(ui, theme, "Open Release >", true).clicked() {
                            actions.push(UiAction::OpenUrl(url.clone()));
                        }
                    }
                });
            }
        });
    });
}

fn render_modals(
    ctx: &egui::Context,
    theme: &QletTheme,
    state: &mut UiState,
    actions: &mut Vec<UiAction>,
) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.show_create_repo_modal = false;
        state.pending_delete_repo = None;
        state.pending_confirm = None;
        state.pending_overwrite_file = None;
        state.pending_vt_upload = None;
        state.show_uninstall_modal = false;
        state.show_onboarding_modal = false;
    }

    let any_modal = state.show_create_repo_modal
        || state.pending_delete_repo.is_some()
        || state.pending_confirm.is_some()
        || state.pending_overwrite_file.is_some()
        || state.pending_vt_upload.is_some()
        || state.show_uninstall_modal
        || state.show_onboarding_modal;

    if any_modal {
        let screen_rect = ctx.screen_rect();
        egui::Area::new(egui::Id::new("qlet_modal_backdrop"))
            .fixed_pos(screen_rect.min)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.allocate_response(screen_rect.size(), egui::Sense::click());
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 145),
                );
            });
    }

    if let Some(confirm) = state.pending_confirm.clone() {
        let (title, body, confirm_lbl, is_danger) = match &confirm {
            ConfirmAction::PushGitRemote => (
                "Confirm Git Push",
                "Push local commits from the current branch to remote 'origin'?".to_string(),
                "Push to Remote",
                false,
            ),
            ConfirmAction::RemoveGitHubAccount { username, .. } => (
                "Remove GitHub Account",
                format!(
                    "Remove @{username} and delete its saved token from your OS keychain?"
                ),
                "Remove Account",
                true,
            ),
            ConfirmAction::ClearStagedUpload => (
                "Clear Staged Upload",
                "Remove all currently staged files from the Upload Center?".to_string(),
                "Clear Staged",
                true,
            ),
            ConfirmAction::DeleteRepoFile { path, .. } => (
                "Delete File on GitHub",
                format!("Delete `{path}` directly from the remote GitHub repository?"),
                "Delete File",
                true,
            ),
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new(body).color(theme.text_primary));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let clicked = if is_danger {
                        danger_button(ui, theme, confirm_lbl).clicked()
                    } else {
                        primary_button(ui, theme, confirm_lbl).clicked()
                    };
                    if clicked {
                        match confirm {
                            ConfirmAction::PushGitRemote => actions.push(UiAction::PushGitRemote),
                            ConfirmAction::RemoveGitHubAccount { account_id, .. } => {
                                actions.push(UiAction::RemoveGitHubAccount { account_id });
                            }
                            ConfirmAction::ClearStagedUpload => {
                                actions.push(UiAction::ClearStagedUpload);
                            }
                            ConfirmAction::DeleteRepoFile {
                                owner,
                                repo,
                                path,
                                branch,
                                message,
                                sha,
                            } => {
                                actions.push(UiAction::DeleteRepoFile {
                                    owner,
                                    repo,
                                    path,
                                    branch,
                                    message,
                                    sha,
                                });
                            }
                        }
                        state.pending_confirm = None;
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.pending_confirm = None;
                    }
                });
            });
    }

    if state.show_create_repo_modal {
        egui::Window::new("Create GitHub Repository")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(RichText::new("Name:").color(theme.text_secondary));
                styled_text_input(ui, theme, &mut state.new_repo_name, "my-project", false, 360.0);
                ui.add_space(4.0);
                ui.label(RichText::new("Description:").color(theme.text_secondary));
                styled_text_input(ui, theme, &mut state.new_repo_desc, "Optional description", false, 360.0);
                ui.add_space(4.0);
                ui.checkbox(&mut state.new_repo_private, RichText::new("Private repository").color(theme.text_secondary));
                ui.checkbox(&mut state.new_repo_auto_init, RichText::new("Initialize with README").color(theme.text_secondary));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, theme, "Create").clicked()
                        && !state.new_repo_name.trim().is_empty()
                    {
                        actions.push(UiAction::CreateRepository(CreateRepoRequest {
                            owner: None,
                            name: state.new_repo_name.trim().to_string(),
                            description: if state.new_repo_desc.trim().is_empty() {
                                None
                            } else {
                                Some(state.new_repo_desc.trim().to_string())
                            },
                            private: state.new_repo_private,
                            auto_init: state.new_repo_auto_init,
                            gitignore_template: None,
                            license_template: None,
                            default_branch: None,
                        }));
                        state.show_create_repo_modal = false;
                        state.new_repo_name.clear();
                        state.new_repo_desc.clear();
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.show_create_repo_modal = false;
                    }
                });
            });
    }

    if let Some(repo) = state.pending_delete_repo.clone() {
        egui::Window::new("Confirm Repository Deletion")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    RichText::new(format!(
                        "This permanently deletes '{}' on GitHub. Type '{}' to confirm.",
                        repo.full_name, repo.name
                    ))
                    .color(theme.danger),
                );
                styled_text_input(ui, theme, &mut state.delete_confirm_text, &repo.name, false, 240.0);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let matched = state.delete_confirm_text.trim() == repo.name;
                    if ui
                        .add_enabled_ui(matched, |ui| danger_button(ui, theme, "Delete Permanently"))
                        .inner
                        .clicked()
                    {
                        actions.push(UiAction::DeleteRepository {
                            owner: repo.owner,
                            repo: repo.name,
                        });
                        state.pending_delete_repo = None;
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.pending_delete_repo = None;
                    }
                });
            });
    }

    if let Some((path, content)) = state.pending_overwrite_file.clone() {
        egui::Window::new("Confirm File Overwrite")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "File already exists:\n{}\n\nOverwrite it?",
                        path.display()
                    ))
                    .color(theme.text_primary),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, theme, "Overwrite").clicked() {
                        actions.push(UiAction::SaveAnalyzerFile { path, content });
                        state.pending_overwrite_file = None;
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.pending_overwrite_file = None;
                    }
                });
            });
    }

    if let Some((path, has_secrets)) = state.pending_vt_upload.clone() {
        egui::Window::new("Confirm VirusTotal File Submission")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    RichText::new(format!("Target file: {}", path.display()))
                        .color(theme.text_primary),
                );
                ui.add_space(6.0);
                if has_secrets {
                    ui.label(
                        RichText::new(
                            "Blocked: Local secret scanner flagged secrets in this file. Remove secrets before uploading to VirusTotal.",
                        )
                        .color(theme.danger),
                    );
                } else {
                    ui.label(
                        RichText::new("Uploading a file sends its contents to VirusTotal. Hash lookup found no existing verdict or you requested a full scan.")
                            .color(theme.text_secondary),
                    );
                    ui.checkbox(
                        &mut state.vt_consent_checked,
                        RichText::new("I explicitly consent to uploading this file's contents to VirusTotal.")
                            .color(theme.text_primary),
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let can_submit = !has_secrets && state.vt_consent_checked;
                    if ui
                        .add_enabled_ui(can_submit, |ui| primary_button(ui, theme, "Upload to VirusTotal"))
                        .inner
                        .clicked()
                    {
                        actions.push(UiAction::SubmitFileToVirusTotalWithConsent {
                            path,
                            has_secrets,
                        });
                        state.pending_vt_upload = None;
                        state.vt_consent_checked = false;
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.pending_vt_upload = None;
                        state.vt_consent_checked = false;
                    }
                });
            });
    }

    if state.show_uninstall_modal {
        egui::Window::new("Uninstall QletManage")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(430.0);
                ui.label(
                    RichText::new("Choose how to uninstall QletManage:")
                        .strong()
                        .color(theme.text_primary),
                );
                ui.add_space(8.0);
                ui.radio_value(
                    &mut state.uninstall_remove_all_data,
                    false,
                    RichText::new("Uninstall app only (Keep settings, accounts & history for reinstall)")
                        .color(theme.text_primary),
                );
                ui.radio_value(
                    &mut state.uninstall_remove_all_data,
                    true,
                    RichText::new("Uninstall & remove ALL app data (Deletes DB, staging & keyring tokens)")
                        .color(theme.danger),
                );

                let can_proceed = if state.uninstall_remove_all_data {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Type UNINSTALL to confirm permanent data removal:")
                            .size(12.0)
                            .color(theme.danger),
                    );
                    styled_text_input(
                        ui,
                        theme,
                        &mut state.uninstall_confirm_text,
                        "UNINSTALL",
                        false,
                        200.0,
                    );
                    state.uninstall_confirm_text.trim() == "UNINSTALL"
                } else {
                    true
                };

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled_ui(can_proceed, |ui| {
                            danger_button(ui, theme, "Confirm Uninstall")
                        })
                        .inner
                        .clicked()
                    {
                        actions.push(UiAction::UninstallApp {
                            remove_all_data: state.uninstall_remove_all_data,
                        });
                        state.show_uninstall_modal = false;
                    }
                    if secondary_button(ui, theme, "Cancel").clicked() {
                        state.show_uninstall_modal = false;
                    }
                });
            });
    }

    if state.show_onboarding_modal {
        egui::Window::new("Welcome to QletManage")
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(480.0);
                ui.horizontal(|ui| {
                    if let Some(tex) = &state.logo_texture {
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(egui::vec2(32.0, 32.0))
                                .corner_radius(CornerRadius::same(7)),
                        );
                    } else {
                        draw_qlet_logo(ui, theme, 32.0);
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Independent Rust-native GitHub & Project Publishing Workspace")
                                .size(14.5)
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.label(
                            RichText::new("Configure your workspace or skip and set up later.")
                                .size(12.0)
                                .color(theme.text_muted),
                        );
                    });
                });
                ui.add_space(8.0);

                elevated_frame(theme).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Privacy & Permissions")
                            .size(13.0)
                            .strong()
                            .color(theme.accent),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "• Credentials are stored in your OS keychain and redacted from logs.\n• ZIPs & folders are staged locally with path-traversal and bomb guards.\n• Files are never uploaded to VirusTotal without explicit consent.",
                        )
                        .size(12.0)
                        .color(theme.text_secondary),
                    );
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("GitHub Token (optional):")
                            .size(12.5)
                            .color(theme.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if link_action_button(ui, theme, "Get Token >", true).clicked() {
                            actions.push(UiAction::OpenUrl(
                                "https://github.com/settings/tokens/new?description=QletManage&scopes=repo,read:org".to_string(),
                            ));
                        }
                    });
                });
                styled_text_input(
                    ui,
                    theme,
                    &mut state.github_token_input,
                    "ghp_... or github_pat_...",
                    true,
                    ui.available_width() - 22.0,
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("VirusTotal API Key (optional):")
                            .size(12.5)
                            .color(theme.text_secondary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if link_action_button(ui, theme, "Get VT Key >", true).clicked() {
                            actions.push(UiAction::OpenUrl(
                                "https://www.virustotal.com/gui/my-apikey".to_string(),
                            ));
                        }
                    });
                });
                styled_text_input(
                    ui,
                    theme,
                    &mut state.vt_key_input,
                    "VirusTotal v3 API Key",
                    true,
                    ui.available_width() - 22.0,
                );

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("wizard_appearance_combo")
                        .selected_text(state.settings.appearance_mode.label())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut state.settings.appearance_mode,
                                AppearanceMode::System,
                                AppearanceMode::System.label(),
                            );
                            ui.selectable_value(
                                &mut state.settings.appearance_mode,
                                AppearanceMode::Dark,
                                AppearanceMode::Dark.label(),
                            );
                            ui.selectable_value(
                                &mut state.settings.appearance_mode,
                                AppearanceMode::Light,
                                AppearanceMode::Light.label(),
                            );
                        });
                    egui::ComboBox::from_id_salt("wizard_palette_combo")
                        .selected_text(state.settings.theme_palette.label())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut state.settings.theme_palette,
                                ThemePalette::Warm,
                                ThemePalette::Warm.label(),
                            );
                            ui.selectable_value(
                                &mut state.settings.theme_palette,
                                ThemePalette::HighContrast,
                                ThemePalette::HighContrast.label(),
                            );
                            ui.selectable_value(
                                &mut state.settings.theme_palette,
                                ThemePalette::Slate,
                                ThemePalette::Slate.label(),
                            );
                            ui.selectable_value(
                                &mut state.settings.theme_palette,
                                ThemePalette::Forest,
                                ThemePalette::Forest.label(),
                            );
                        });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Default Staging Directory:")
                        .size(12.5)
                        .color(theme.text_secondary),
                );
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 110.0).max(160.0);
                    styled_text_input(
                        ui,
                        theme,
                        &mut state.staging_dir_input,
                        "Staging folder path",
                        false,
                        w,
                    );
                    if secondary_button(ui, theme, "Browse...").clicked() {
                        actions.push(UiAction::PickStagingFolder);
                    }
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, theme, "Finish Setup").clicked() {
                        if !state.github_token_input.trim().is_empty() {
                            actions.push(UiAction::ConnectGitHubToken {
                                token: state.github_token_input.trim().to_string(),
                            });
                            state.github_token_input.clear();
                        }
                        if !state.vt_key_input.trim().is_empty() {
                            actions.push(UiAction::SaveVirusTotalKey {
                                api_key: state.vt_key_input.trim().to_string(),
                            });
                            state.vt_key_input.clear();
                        }
                        state.settings.staging_dir = PathBuf::from(state.staging_dir_input.trim());
                        actions.push(UiAction::SaveSettings(state.settings.clone()));
                        state.show_onboarding_modal = false;
                        actions.push(UiAction::CompleteOnboarding { skip: false });
                    }
                    if secondary_button(ui, theme, "Skip & Configure Later").clicked() {
                        state.show_onboarding_modal = false;
                        actions.push(UiAction::CompleteOnboarding { skip: true });
                    }
                });
            });
    }
}

fn render_toasts(ctx: &egui::Context, theme: &QletTheme, state: &mut UiState) {
    let lifetime = 4.0_f32;
    state
        .toasts
        .retain(|t| t.created_at.elapsed().as_secs_f32() < lifetime);
    if state.toasts.is_empty() {
        return;
    }
    if !state.settings.reduced_motion {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }

    egui::Area::new(egui::Id::new("qlet_toasts"))
        .order(egui::Order::Tooltip)
        .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
        .show(ctx, |ui| {
            let mut dismiss_id = None;
            for t in state.toasts.iter().rev().take(3) {
                let age = t.created_at.elapsed().as_secs_f32();
                let alpha = if state.settings.reduced_motion {
                    1.0
                } else if age < 0.18 {
                    age / 0.18
                } else if age > lifetime - 0.35 {
                    ((lifetime - age) / 0.35).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let border = if t.is_error {
                    theme.danger
                } else {
                    theme.success
                };
                let bg = theme.surface_2.gamma_multiply(alpha.max(0.2));
                let border_col = border.gamma_multiply(alpha.max(0.2));

                Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, border_col))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&t.title)
                                    .size(13.0)
                                    .strong()
                                    .color(border_col),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if link_action_button(ui, theme, "×", false).clicked() {
                                        dismiss_id = Some(t.id);
                                    }
                                },
                            );
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(&t.message)
                                .size(12.0)
                                .color(theme.text_secondary),
                        );
                        ui.add_space(6.0);
                        let frac = (1.0 - age / lifetime).clamp(0.0, 1.0);
                        thin_health_bar(ui, theme, frac, border_col);
                    });
                ui.add_space(6.0);
            }
            if let Some(id) = dismiss_id {
                state.toasts.retain(|t| t.id != id);
            }
        });
}
