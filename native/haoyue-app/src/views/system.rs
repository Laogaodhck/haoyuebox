//! 系统工具：网络检测、打印机管理、设置与更新。

use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::app::{Toast, ToastKind};
use crate::printing;
use crate::state::{data_dir, Settings, ThemeMode};
use crate::sysutil::{InstalledApp, JunkStats, JunkTarget};
use crate::task::{now_secs, Job};
use crate::theme::{fs, radius, Palette};

/// 顶部页签：功能菜单 + 子页。
const SECTIONS: &[&str] = &[
    "功能菜单",
    "网络检测",
    "打印机",
    "设置",
    "软件卸载",
    "垃圾清理",
];

const UPDATE_API: &str = "https://api.github.com/repos/Laogaodhck/haoyuebox/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/Laogaodhck/haoyuebox/releases/latest";

/// 探测节点。
const PROBES: &[(&str, &str, u16)] = &[
    ("百度", "www.baidu.com", 443),
    ("腾讯", "www.qq.com", 443),
    ("阿里", "www.aliyun.com", 443),
    ("GitHub", "github.com", 443),
];

const DNS_DOMAINS: &[&str] = &["www.baidu.com", "www.qq.com"];

struct ProbeResult {
    name: String,
    target: String,
    ok: bool,
    ms: u128,
}

struct DnsResult {
    domain: String,
    ok: bool,
    addr: String,
    ms: u128,
}

#[derive(Clone)]
enum UpdateState {
    Idle,
    Checking,
    Latest,
    Available {
        tag: String,
        url: String,
        asset: Option<String>,
    },
    Downloading {
        tag: String,
    },
    Ready {
        tag: String,
        path: String,
    },
    Failed(String),
}

/// 检查更新结果：版本标签、发布页地址、安装包直链（无安装包时为 None）。
type UpdateInfo = (String, String, Option<String>);

/// 垃圾扫描/清理任务完成结果。
enum JunkOutcome {
    Scanned(Vec<JunkStats>),
    Cleaned {
        freed: Vec<JunkStats>,
        skipped: usize,
    },
}

pub struct SystemView {
    /// 左参数栏宽度（可拖拽，0 表示未初始化）
    pub pane_width: f32,
    /// 0 = 菜单，1..=3 = 子页（网络 / 打印机 / 设置）
    sub: usize,
    probes: Vec<ProbeResult>,
    dns: Vec<DnsResult>,
    probing: bool,
    /// 探测线程结果通道（异步执行，避免阻塞 UI 线程）
    probe_rx: Option<Receiver<(Vec<ProbeResult>, Vec<DnsResult>)>>,
    /// ipconfig 摘要缓存：仅在进入网络页或点击「重新检测」时刷新
    net_info: Option<String>,
    printers: Vec<String>,
    test_printer: String,
    update: UpdateState,
    update_rx: Option<Receiver<Result<Option<UpdateInfo>, String>>>,
    download_rx: Option<Receiver<Result<(String, String), String>>>,
    log_note: String,
    reset_confirm: bool,
    // 软件卸载
    apps: Vec<InstalledApp>,
    app_query: String,
    app_target: Option<InstalledApp>,
    uninstall_confirm: bool,
    uninstall_note: String,
    // 垃圾清理
    junk_targets: Vec<JunkTarget>,
    junk_selected: Vec<bool>,
    junk_stats: Vec<JunkStats>,
    junk_scanned: bool,
    junk_min_hours: u32,
    junk_job: Option<Job<JunkOutcome>>,
    junk_confirm: bool,
    junk_note: String,
    junk_result: String,
}

impl Default for SystemView {
    fn default() -> Self {
        Self {
            pane_width: 360.0,
            sub: 0,
            probes: Vec::new(),
            dns: Vec::new(),
            probing: false,
            probe_rx: None,
            net_info: None,
            printers: Vec::new(),
            test_printer: String::new(),
            update: UpdateState::Idle,
            update_rx: None,
            download_rx: None,
            log_note: String::new(),
            reset_confirm: false,
            apps: Vec::new(),
            app_query: String::new(),
            app_target: None,
            uninstall_confirm: false,
            uninstall_note: String::new(),
            junk_targets: Vec::new(),
            junk_selected: Vec::new(),
            junk_stats: Vec::new(),
            junk_scanned: false,
            junk_min_hours: 24,
            junk_job: None,
            junk_confirm: false,
            junk_note: String::new(),
            junk_result: String::new(),
        }
    }
}

impl SystemView {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
        settings: &mut Settings,
    ) -> Option<ThemeMode> {
        let mut theme_change = None;
        super::panel(ui, p, |ui| {
            super::page_header(
                ui,
                p,
                "系统工具",
                "网络检测 · 打印机 · 软件卸载 · 垃圾清理 · 设置与更新",
            );
            let mut cur = self.sub;
            super::subnav(ui, p, SECTIONS, &mut cur);
            if cur != self.sub {
                self.sub = cur;
                self.init_sub(cur);
            }
            super::divider(ui, p);
            match self.sub {
                0 => self.ui_menu(ui, p, toast, ctx),
                1 => self.ui_net(ui, p, ctx),
                2 => self.ui_printer(ui, p, toast, ctx),
                3 => theme_change = self.ui_settings(ui, p, toast, ctx, settings),
                4 => self.ui_uninstall(ui, p, toast, ctx),
                _ => self.ui_junk(ui, p, toast, ctx),
            }
        });
        theme_change
    }

    fn init_sub(&mut self, sub: usize) {
        match sub {
            1 => self.refresh_net(),
            2 => {
                self.printers = printing::printers();
                if self.test_printer.is_empty() {
                    self.test_printer = printing::default_printer();
                }
            }
            4 => self.refresh_apps(),
            5 => self.enter_junk(),
            _ => {}
        }
    }

    fn refresh_apps(&mut self) {
        self.apps = crate::sysutil::list_installed();
        self.app_target = None;
        self.uninstall_confirm = false;
    }

    fn enter_junk(&mut self) {
        if self.junk_targets.is_empty() {
            self.junk_targets = crate::sysutil::junk_targets();
            self.junk_selected = vec![true; self.junk_targets.len()];
            self.junk_stats = vec![JunkStats::default(); self.junk_targets.len()];
        }
        if !self.junk_scanned && self.junk_job.is_none() {
            self.start_junk_scan();
        }
    }

    fn start_junk_scan(&mut self) {
        if self.junk_job.is_some() {
            return;
        }
        let targets = self.junk_targets.clone();
        let age = self.junk_min_hours as u64 * 3600;
        let now = now_secs();
        self.junk_job = Some(Job::spawn_ctx(
            "扫描垃圾文件",
            now,
            targets.len(),
            move |ctx| {
                let stats = targets
                    .iter()
                    .map(|t| {
                        ctx.inc();
                        crate::sysutil::scan_junk(t, age)
                    })
                    .collect();
                JunkOutcome::Scanned(stats)
            },
        ));
        self.junk_note = "正在扫描临时文件…".to_owned();
        self.junk_confirm = false;
    }

    fn start_junk_clean(&mut self) {
        if self.junk_job.is_some() {
            return;
        }
        let targets: Vec<JunkTarget> = self
            .junk_targets
            .iter()
            .zip(self.junk_selected.iter())
            .filter(|(_, sel)| **sel)
            .map(|(t, _)| t.clone())
            .collect();
        if targets.is_empty() {
            self.junk_note = "请先勾选要清理的分类".to_owned();
            return;
        }
        let age = self.junk_min_hours as u64 * 3600;
        let now = now_secs();
        self.junk_job = Some(Job::spawn_ctx(
            "清理垃圾文件",
            now,
            targets.len(),
            move |ctx| {
                let mut freed = Vec::with_capacity(targets.len());
                let mut skipped = 0usize;
                for t in &targets {
                    ctx.inc();
                    let (s, sk) = crate::sysutil::clean_junk(t, age);
                    skipped += sk;
                    freed.push(s);
                }
                JunkOutcome::Cleaned { freed, skipped }
            },
        ));
        self.junk_note = "正在清理选中的垃圾文件…".to_owned();
        self.junk_confirm = false;
    }

    fn ui_menu(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        _toast: &mut Toast,
        _ctx: &egui::Context,
    ) {
        // 低高度窗口下菜单卡片可滚动，避免第 5 张卡片被窗口下缘裁掉
        egui::ScrollArea::vertical()
            .id_salt("sys-menu-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (badge_char, title, desc, enabled, target) in [
                    (
                        "卸",
                        "软件卸载",
                        "列出本机已安装软件 · 搜索筛选 · 一键启动卸载",
                        true,
                        Some(4usize),
                    ),
                    (
                        "清",
                        "垃圾清理",
                        "临时文件 · 崩溃转储 · 错误报告 · 勾选清理",
                        true,
                        Some(5),
                    ),
                    (
                        "网",
                        "网络检测",
                        "网卡与 IP 信息 · 连通性检测 · DNS 解析测试",
                        true,
                        Some(1usize),
                    ),
                    (
                        "印",
                        "打印机",
                        "本机打印机列表 · 系统添加向导 · 打印测试页",
                        true,
                        Some(2),
                    ),
                    (
                        "设",
                        "设置",
                        "主题外观 · 启动模块 · 数据与缓存 · 关于与版本",
                        true,
                        Some(3),
                    ),
                ] {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 64.0),
                        egui::Sense::click(),
                    );
                    let hovered = resp.hovered() && enabled;
                    let painter = ui.painter();
                    painter.rect(
                        rect,
                        egui::CornerRadius::same(radius::LG),
                        if hovered { p.hover } else { p.card },
                        egui::Stroke::new(1.0_f32, if hovered { p.accent } else { p.border }),
                        egui::StrokeKind::Inside,
                    );
                    let badge = egui::Rect::from_min_size(
                        rect.min + egui::vec2(14.0, 16.0),
                        egui::vec2(32.0, 32.0),
                    );
                    painter.rect_filled(
                        badge,
                        egui::CornerRadius::same(radius::SM),
                        if enabled { p.accent_soft } else { p.canvas },
                    );
                    painter.text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        badge_char,
                        egui::FontId::proportional(fs::LABEL),
                        if enabled {
                            p.accent
                        } else {
                            p.text_dim.gamma_multiply(0.6)
                        },
                    );
                    painter.text(
                        egui::pos2(badge.right() + 12.0, rect.center().y - 9.0),
                        egui::Align2::LEFT_CENTER,
                        title,
                        egui::FontId::proportional(fs::LABEL),
                        if enabled { p.text } else { p.text_dim },
                    );
                    painter.text(
                        egui::pos2(badge.right() + 12.0, rect.center().y + 10.0),
                        egui::Align2::LEFT_CENTER,
                        desc,
                        egui::FontId::proportional(fs::SMALL),
                        p.text_dim,
                    );
                    painter.text(
                        egui::pos2(rect.right() - 16.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        if enabled { "›" } else { "开发中" },
                        egui::FontId::proportional(if enabled { 16.0 } else { fs::SMALL }),
                        if enabled {
                            if hovered {
                                p.accent
                            } else {
                                p.text_dim
                            }
                        } else {
                            p.text_dim.gamma_multiply(0.8)
                        },
                    );
                    if resp.clicked() {
                        if let Some(sub) = target {
                            self.sub = sub;
                            self.init_sub(sub);
                        }
                    }
                    ui.add_space(8.0);
                }
            });
    }

    // ---------- 网络检测 ----------

    fn refresh_net(&mut self) {
        if self.probing {
            return;
        }
        self.probing = true;
        self.probes.clear();
        self.dns.clear();
        self.net_info = None;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(probe_all());
        });
        self.probe_rx = Some(rx);
    }

    /// 轮询后台探测线程（不阻塞 UI）。
    fn poll_probe(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.probe_rx else {
            return;
        };
        match rx.try_recv() {
            Ok((probes, dns)) => {
                self.probes = probes;
                self.dns = dns;
                self.probing = false;
                self.probe_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.probing = false;
                self.probe_rx = None;
            }
        }
    }

    fn ui_net(&mut self, ui: &mut egui::Ui, p: &Palette, ctx: &egui::Context) {
        self.poll_probe(ctx);
        // 进入页面时读一次 ipconfig，此后仅在点击「重新检测」时刷新（避免每帧起进程卡 UI）
        if self.net_info.is_none() {
            self.net_info = Some(local_ipconfig());
        }
        let info = self.net_info.clone().unwrap_or_default();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "本机网络接口");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::icon_button(ui, p, "重新检测").clicked() {
                            self.refresh_net();
                        }
                    });
                });
                super::hint(ui, p, "ipconfig /all 关键行摘要");
                ui.add_space(4.0);
                let h = (ui.available_height() - 12.0).max(160.0);
                egui::Frame::new()
                    .fill(p.canvas)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .corner_radius(egui::CornerRadius::same(radius::SM))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_height(h - 22.0);
                        // 外层参数栏已可滚动，这里不再嵌套第二层滚动容器
                        super::mono(ui, p, &info);
                    });
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "连通性检测");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.probing {
                            super::chip(ui, p, "检测中", p.accent);
                        } else if !self.probes.is_empty() {
                            let ok = self.probes.iter().filter(|x| x.ok).count();
                            super::chip(
                                ui,
                                p,
                                &format!("{ok}/{} 可达", self.probes.len()),
                                if ok == self.probes.len() {
                                    p.green
                                } else {
                                    p.warn
                                },
                            );
                        }
                    });
                });
                if self.probes.is_empty() && self.dns.is_empty() {
                    super::busy_row(ui, p, "正在检测节点连通性与 DNS 解析…");
                    return;
                }
                ui.add_space(4.0);
                super::table(
                    ui,
                    p,
                    &["节点", "目标", "延迟", "结果"],
                    self.probes.len(),
                    |ui, i| {
                        let probe = &self.probes[i];
                        super::cell(ui, p, &probe.name);
                        super::cell_dim(ui, p, &probe.target);
                        super::cell_dim(
                            ui,
                            p,
                            if probe.ok {
                                format!("{} ms", probe.ms)
                            } else {
                                "—".to_owned()
                            },
                        );
                        super::chip(
                            ui,
                            p,
                            if probe.ok { "连通" } else { "不通" },
                            if probe.ok { p.green } else { p.danger },
                        );
                    },
                );
                if !self.dns.is_empty() {
                    ui.add_space(8.0);
                    super::section_title(ui, p, "DNS 解析");
                    super::table(
                        ui,
                        p,
                        &["域名", "解析结果", "耗时"],
                        self.dns.len(),
                        |ui, i| {
                            let dns = &self.dns[i];
                            super::cell(ui, p, &dns.domain);
                            super::cell_dim(
                                ui,
                                p,
                                if dns.ok {
                                    dns.addr.clone()
                                } else {
                                    "解析失败".to_owned()
                                },
                            );
                            super::cell_dim(
                                ui,
                                p,
                                if dns.ok {
                                    format!("{} ms", dns.ms)
                                } else {
                                    "—".to_owned()
                                },
                            );
                        },
                    );
                }
                ui.add_space(10.0);
                let ok_nodes = self.probes.iter().filter(|x| x.ok).count();
                let ok_dns = self.dns.iter().filter(|x| x.ok).count();
                let (summary, color) = if ok_nodes == 0 && ok_dns == 0 {
                    (
                        "无法连接外网：所有探测节点与域名解析均失败，请检查网络连接。".to_owned(),
                        p.danger,
                    )
                } else if ok_nodes < self.probes.len() || ok_dns < self.dns.len() {
                    (
                        format!(
                            "网络不稳定：{}/{} 个节点连通，{}/{} 个域名解析成功。",
                            ok_nodes,
                            self.probes.len(),
                            ok_dns,
                            self.dns.len()
                        ),
                        p.warn,
                    )
                } else {
                    let min = self
                        .probes
                        .iter()
                        .filter(|x| x.ok)
                        .map(|x| x.ms)
                        .min()
                        .unwrap_or(0);
                    (
                        format!("网络连通正常：全部节点可达，最快 {min} ms，域名解析正常。"),
                        p.green,
                    )
                };
                super::card(ui, p, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, color);
                        ui.label(egui::RichText::new(summary).size(fs::BODY).color(p.text));
                    });
                });
            });
        });
    }

    // ---------- 打印机 ----------

    fn ui_printer(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "本机打印机");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        super::chip(
                            ui,
                            p,
                            &format!("{} 台", self.printers.len()),
                            if self.printers.is_empty() {
                                p.text_dim
                            } else {
                                p.green
                            },
                        );
                    });
                });
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "刷新").clicked() {
                        self.printers = printing::printers();
                    }
                    if super::icon_button(ui, p, "打开添加打印机向导").clicked() {
                        run_command("rundll32.exe", &["printui.dll,PrintUIEntry", "/il"]);
                        toast.show(ctx, ToastKind::Info, "已打开系统「添加打印机」向导");
                    }
                    if super::icon_button(ui, p, "打开系统打印设置").clicked() {
                        run_command("cmd.exe", &["/c", "start", "", "ms-settings:printers"]);
                        toast.show(ctx, ToastKind::Info, "已打开系统打印设置");
                    }
                });
                super::divider(ui, p);
                if self.printers.is_empty() {
                    super::empty_state(ui, p, "未检测到打印机", "点击上方按钮打开系统添加向导");
                }
                let default_name = if self.printers.is_empty() {
                    String::new()
                } else {
                    printing::default_printer()
                };
                for name in &self.printers {
                    let is_default = !default_name.is_empty() && *name == default_name;
                    egui::Frame::new()
                        .fill(p.card)
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .corner_radius(egui::CornerRadius::same(radius::SM))
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                super::inline_icon(ui, super::icons::Icon::Print, p.text_dim);
                                ui.label(
                                    egui::RichText::new(super::elide(name, 28))
                                        .size(fs::BODY)
                                        .color(p.text),
                                );
                                if is_default {
                                    super::chip(ui, p, "默认", p.green);
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "打印测试页");
                super::hint(ui, p, "输出 A4 标线测试页，用于检查驱动与走纸是否正常");
                ui.add_space(8.0);
                super::form_row(ui, p, "测试打印机", |ui| {
                    egui::ComboBox::from_id_salt("sys-printer")
                        .width(220.0)
                        .selected_text(if self.test_printer.is_empty() {
                            "（未选择）".to_owned()
                        } else {
                            self.test_printer.clone()
                        })
                        .show_ui(ui, |ui| {
                            for name in &self.printers {
                                ui.selectable_value(&mut self.test_printer, name.clone(), name);
                            }
                        });
                });
                ui.add_space(6.0);
                if super::primary_button_enabled(ui, p, !self.test_printer.is_empty(), "打印测试页")
                    .clicked()
                {
                    let page = test_page();
                    match printing::print_image(&page, &self.test_printer, 1) {
                        Ok(()) => toast.show(ctx, ToastKind::Ok, "测试页已发送到打印机"),
                        Err(e) => toast.show(ctx, ToastKind::Err, e),
                    }
                }
                super::divider(ui, p);
                super::hint(
                    ui,
                    p,
                    "打印通过 Windows GDI 直接输出，不弹出浏览器打印对话框",
                );
            });
        });
    }

    // ---------- 设置 ----------

    // ---------- 软件卸载 ----------

    fn ui_uninstall(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
    ) {
        let query = self.app_query.trim().to_lowercase();
        let rows: Vec<InstalledApp> = self
            .apps
            .iter()
            .filter(|a| {
                query.is_empty()
                    || a.name.to_lowercase().contains(&query)
                    || a.publisher.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        let total = self.apps.len();
        let mut picked: Option<InstalledApp> = None;
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "软件卸载");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::icon_button(ui, p, "重新扫描").clicked() {
                            self.refresh_apps();
                        }
                    });
                });
                super::hint(
                    ui,
                    p,
                    "读取注册表卸载项；卸载由软件自带程序执行，可能弹出 UAC",
                );
                super::form_row(ui, p, "搜索", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.app_query)
                            .hint_text("名称或发布者")
                            .desired_width(150.0),
                    );
                });
                super::hint(
                    ui,
                    p,
                    &format!("已安装 {} 个软件，当前显示 {} 个", total, rows.len()),
                );
                super::divider(ui, p);
                if let Some(app) = self.app_target.clone() {
                    ui.label(
                        egui::RichText::new(&app.name)
                            .size(fs::LABEL)
                            .strong()
                            .color(p.text),
                    );
                    let ver = if app.version.is_empty() {
                        "-"
                    } else {
                        &app.version
                    };
                    let pubr = if app.publisher.is_empty() {
                        "-"
                    } else {
                        &app.publisher
                    };
                    super::hint(ui, p, &format!("版本：{ver}"));
                    super::hint(ui, p, &format!("发布者：{pubr}"));
                    super::hint(ui, p, &format!("占用：{}", app.size_text()));
                    if !app.install_location.is_empty() {
                        super::mono(ui, p, &app.install_location);
                    }
                    ui.add_space(6.0);
                    if !self.uninstall_confirm {
                        if super::danger_button(ui, p, "卸载此软件…").clicked() {
                            self.uninstall_confirm = true;
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("将调用该软件自带卸载程序，确认继续？")
                                .size(fs::SMALL)
                                .color(p.warn),
                        );
                        ui.horizontal(|ui| {
                            if super::danger_button(ui, p, "确认卸载").clicked() {
                                self.uninstall_confirm = false;
                                match crate::sysutil::launch_uninstall(&app) {
                                    Ok(()) => {
                                        self.uninstall_note =
                                            format!("已启动 {} 的卸载程序", app.name);
                                        toast.show(ctx, ToastKind::Info, "已启动卸载程序");
                                    }
                                    Err(e) => {
                                        self.uninstall_note = e.clone();
                                        toast.show(ctx, ToastKind::Err, e);
                                    }
                                }
                            }
                            if super::icon_button(ui, p, "取消").clicked() {
                                self.uninstall_confirm = false;
                            }
                        });
                    }
                    if !app.install_location.is_empty() {
                        let path = std::path::PathBuf::from(&app.install_location);
                        if path.is_dir() && super::icon_button(ui, p, "打开安装目录").clicked()
                        {
                            run_command("explorer.exe", &[&path.display().to_string()]);
                        }
                    }
                    if !self.uninstall_note.is_empty() {
                        super::hint(ui, p, &self.uninstall_note);
                    }
                } else {
                    super::hint(ui, p, "在右侧列表点击「卸载」选择软件");
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "已安装软件列表");
                if rows.is_empty() {
                    super::empty_state(ui, p, "没有匹配的软件", "点击「重新扫描」读取本机安装记录");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(560.0)
                        .show(ui, |ui| {
                            super::table(
                                ui,
                                p,
                                &["名称", "版本", "发布者", "占用", "操作"],
                                rows.len(),
                                |ui, i| {
                                    let app = &rows[i];
                                    super::cell(ui, p, super::elide(&app.name, 44));
                                    let ver = if app.version.is_empty() {
                                        "-"
                                    } else {
                                        &app.version
                                    };
                                    let pubr = if app.publisher.is_empty() {
                                        "-"
                                    } else {
                                        &app.publisher
                                    };
                                    super::cell_dim(ui, p, ver);
                                    super::cell_dim(ui, p, super::elide(pubr, 26));
                                    super::cell_dim(ui, p, app.size_text());
                                    if super::icon_button(ui, p, "卸载").clicked() {
                                        picked = Some(app.clone());
                                    }
                                },
                            );
                        });
                }
            });
        });
        if let Some(app) = picked {
            self.app_target = Some(app);
            self.uninstall_confirm = false;
            self.uninstall_note.clear();
        }
    }

    // ---------- 垃圾清理 ----------

    fn ui_junk(&mut self, ui: &mut egui::Ui, p: &Palette, toast: &mut Toast, ctx: &egui::Context) {
        let mut outcome: Option<JunkOutcome> = None;
        if let Some(job) = self.junk_job.as_mut() {
            if let Some(v) = job.poll() {
                outcome = Some(v);
            }
        }
        if let Some(v) = outcome {
            self.junk_job = None;
            match v {
                JunkOutcome::Scanned(stats) => {
                    self.junk_stats = stats;
                    self.junk_scanned = true;
                    let files: usize = self.junk_stats.iter().map(|s| s.files).sum();
                    let bytes: u64 = self.junk_stats.iter().map(|s| s.bytes).sum();
                    self.junk_note = format!(
                        "扫描完成：{} 个文件，可释放 {}",
                        files,
                        JunkStats { files, bytes }.size_text()
                    );
                }
                JunkOutcome::Cleaned { freed, skipped } => {
                    let files: usize = freed.iter().map(|s| s.files).sum();
                    let bytes: u64 = freed.iter().map(|s| s.bytes).sum();
                    let size = JunkStats { files, bytes }.size_text();
                    self.junk_result = if skipped > 0 {
                        format!(
                            "已清理 {} 个文件，释放 {}，跳过 {} 个占用中/无权限文件",
                            files, size, skipped
                        )
                    } else {
                        format!("已清理 {} 个文件，释放 {}", files, size)
                    };
                    toast.show(ctx, ToastKind::Ok, "垃圾清理完成");
                    self.junk_scanned = false;
                    self.start_junk_scan();
                }
            }
        }
        if self.junk_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        let busy = self.junk_job.is_some();
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "垃圾清理");
                super::hint(ui, p, "只清理明确的临时/报告目录，不触碰文档、照片与软件数据");
                super::form_row(ui, p, "清理时限", |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.junk_min_hours)
                            .range(0..=720)
                            .suffix(" 小时"),
                    );
                });
                super::hint(ui, p, "只清理修改时间早于此的文件（0 = 不限制）");
                ui.add_space(4.0);
                for (i, t) in self.junk_targets.iter().enumerate() {
                    let stats = self.junk_stats.get(i).cloned().unwrap_or_default();
                    let label = format!(
                        "{}（{} 个 · {}）",
                        t.name,
                        stats.files,
                        stats.size_text()
                    );
                    ui.checkbox(&mut self.junk_selected[i], label);
                    super::hint(ui, p, t.desc);
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if super::icon_button_enabled(ui, p, !busy, "重新扫描").clicked() {
                        self.junk_result.clear();
                        self.start_junk_scan();
                    }
                    ui.add_enabled_ui(!busy && self.junk_scanned, |ui| {
                        if super::danger_button(ui, p, "清理所选").clicked() {
                            self.junk_confirm = true;
                        }
                    });
                });
                if self.junk_confirm {
                    ui.label(
                        egui::RichText::new("将永久删除所选分类中超龄的临时文件，确认继续？")
                            .size(fs::SMALL)
                            .color(p.warn),
                    );
                    ui.horizontal(|ui| {
                        if super::danger_button(ui, p, "确认清理").clicked() {
                            self.start_junk_clean();
                        }
                        if super::icon_button(ui, p, "取消").clicked() {
                            self.junk_confirm = false;
                        }
                    });
                }
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                ui.horizontal(|ui| {
                    super::section_title(ui, p, "扫描结果");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !busy && self.junk_scanned {
                            let files: usize = self.junk_stats.iter().map(|s| s.files).sum();
                            let bytes: u64 = self.junk_stats.iter().map(|s| s.bytes).sum();
                            super::chip(
                                ui,
                                p,
                                &format!(
                                    "合计 {} 个 · {}",
                                    files,
                                    JunkStats { files, bytes }.size_text()
                                ),
                                p.accent,
                            );
                        }
                    });
                });
                if let Some(job) = self.junk_job.as_ref() {
                    super::job_row(ui, p, "处理中…", Some(job));
                }
                if !self.junk_result.is_empty() {
                    super::hint(ui, p, &self.junk_result);
                }
                if !self.junk_note.is_empty() {
                    super::hint(ui, p, &self.junk_note);
                }
                ui.add_space(6.0);
                if self.junk_targets.is_empty() {
                    super::empty_state(ui, p, "没有可清理的目录", "未检测到临时目录");
                } else {
                    let rows = self.junk_targets.clone();
                    let stats = self.junk_stats.clone();
                    super::table(
                        ui,
                        p,
                        &["分类", "说明", "文件数", "占用"],
                        rows.len(),
                        |ui, i| {
                            let t = &rows[i];
                            let s = stats.get(i).cloned().unwrap_or_default();
                            super::cell(ui, p, t.name);
                            super::cell_dim(ui, p, t.desc);
                            let files = if self.junk_scanned {
                                format!("{}", s.files)
                            } else {
                                "-".to_owned()
                            };
                            let size = if self.junk_scanned {
                                s.size_text()
                            } else {
                                "-".to_owned()
                            };
                            super::cell_dim(ui, p, files);
                            super::cell_dim(ui, p, size);
                        },
                    );
                }
                ui.add_space(10.0);
                super::card(ui, p, |ui| {
                    ui.label(
                        egui::RichText::new("清理说明")
                            .size(fs::LABEL)
                            .strong()
                            .color(p.text),
                    );
                    super::hint(
                        ui,
                        p,
                        "只扫描并删除用户临时文件、系统临时文件、崩溃转储与 Windows 错误报告；正在使用或无权限的文件会跳过。",
                    );
                    super::hint(
                        ui,
                        p,
                        "清理前可先「重新扫描」确认占用大小，清理后会自动再扫描一次。",
                    );
                });
            });
        });
    }

    fn ui_settings(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        toast: &mut Toast,
        ctx: &egui::Context,
        settings: &mut Settings,
    ) -> Option<ThemeMode> {
        let mut theme_change = None;
        ui.horizontal_top(|ui| {
            super::pane(ui, p, self.pane_width, |ui| {
                super::section_title(ui, p, "外观与启动");
                super::form_row(ui, p, "主题", |ui| {
                    for (mode, label) in [
                        (ThemeMode::Dark, "深色"),
                        (ThemeMode::Light, "浅色"),
                        (ThemeMode::FollowSystem, "跟随系统"),
                    ] {
                        let active = settings.theme == mode;
                        if ui.selectable_label(active, label).clicked() && !active {
                            settings.theme = mode;
                            settings.save();
                            theme_change = Some(mode);
                        }
                    }
                });
                super::form_row(ui, p, "界面缩放", |ui| {
                    let auto_target = crate::responsive::auto_zoom_for_ctx(ctx).unwrap_or(1.0);
                    let selected = if settings.ui_scale_auto {
                        format!("自动（{:.2}×）", auto_target)
                    } else {
                        format!("{:.2}×", settings.ui_scale.clamp(0.8, 1.4))
                    };
                    egui::ComboBox::from_id_salt("ui-scale")
                        .width(118.0)
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(settings.ui_scale_auto, "自动（跟随屏幕）")
                                .clicked()
                            {
                                settings.ui_scale_auto = true;
                                crate::responsive::apply_zoom(ctx, settings);
                                settings.save();
                            }
                            for v in [0.9f32, 1.0, 1.1, 1.2, 1.3] {
                                let is_cur =
                                    !settings.ui_scale_auto && (settings.ui_scale - v).abs() < 0.01;
                                if ui.selectable_label(is_cur, format!("{:.2}×", v)).clicked() {
                                    settings.ui_scale_auto = false;
                                    settings.ui_scale = v;
                                    crate::responsive::apply_zoom(ctx, settings);
                                    settings.save();
                                }
                            }
                        });
                });
                super::hint(
                    ui,
                    p,
                    "自动：按显示器分辨率与系统缩放调整界面比例；仍可手动选择固定倍率",
                );
                super::hint(
                    ui,
                    p,
                    "跟随系统读取 Windows 深色/浅色应用模式，系统切换时自动更新",
                );
                super::form_row(ui, p, "启动进入", |ui| {
                    let mut home = settings.start_home;
                    if ui.checkbox(&mut home, "启动时回到首页").changed() {
                        settings.start_home = home;
                        settings.save();
                    }
                });
                super::hint(ui, p, "取消勾选则停留在上次使用的模块");
                super::divider(ui, p);
                super::section_title(ui, p, "关于");
                super::hint(
                    ui,
                    p,
                    &format!("软件版本 v{} · Rust 原生桌面版", crate::assets::version()),
                );
                super::hint(ui, p, "作者：老高 · QQ 846193 · 许可：MIT（开源免费）");
                super::hint(ui, p, "纯本地离线工具，不上传、不收集任何数据。");
            });
            super::pane_handle(ui, p, &mut self.pane_width);
            super::work(ui, p, |ui| {
                super::section_title(ui, p, "数据与维护");
                let size = std::fs::metadata(data_dir().join("settings.json"))
                    .map(|m| m.len())
                    .unwrap_or(0);
                super::hint(ui, p, &format!("设置文件：{} 字节", size));
                super::mono(ui, p, &format!("数据目录：{}", data_dir().display()));
                ui.add_space(6.0);
                super::toolbar(ui, |ui| {
                    if super::icon_button(ui, p, "导出诊断日志").clicked() {
                        let text = crate::diag::export_text(crate::assets::version());
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("浩玥工具箱-诊断日志.txt")
                            .save_file()
                        {
                            match std::fs::write(&path, text) {
                                Ok(()) => {
                                    self.log_note = format!("已导出：{}", path.display());
                                    toast.show(ctx, ToastKind::Ok, "诊断日志已导出");
                                }
                                Err(e) => {
                                    self.log_note = format!("导出失败：{e}");
                                    toast.show(ctx, ToastKind::Err, self.log_note.clone());
                                }
                            }
                        }
                    }
                    if super::icon_button(ui, p, "打开数据目录").clicked() {
                        run_command("explorer.exe", &[&data_dir().display().to_string()]);
                    }
                    if super::icon_button(ui, p, "备份设置").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("浩玥工具箱-设置备份.json")
                            .save_file()
                        {
                            match std::fs::copy(data_dir().join("settings.json"), &path) {
                                Ok(_) => {
                                    self.log_note = format!("设置已备份到：{}", path.display());
                                    toast.show(ctx, ToastKind::Ok, "设置已备份");
                                }
                                Err(e) => {
                                    self.log_note = format!("备份失败：{e}");
                                    toast.show(ctx, ToastKind::Err, self.log_note.clone());
                                }
                            }
                        }
                    }
                    if super::icon_button(ui, p, "恢复设置").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("设置备份", &["json"])
                            .pick_file()
                        {
                            match Settings::load_from(&path) {
                                Ok(loaded) => {
                                    *settings = loaded;
                                    settings.save();
                                    crate::responsive::apply_zoom(ctx, settings);
                                    self.log_note = format!("已从 {} 恢复设置", path.display());
                                    toast.show(ctx, ToastKind::Ok, "设置已恢复");
                                    theme_change = Some(settings.theme);
                                }
                                Err(e) => {
                                    self.log_note = format!("恢复失败：{e}");
                                    toast.show(ctx, ToastKind::Err, self.log_note.clone());
                                }
                            }
                        }
                    }
                });
                if !self.log_note.is_empty() {
                    super::hint(ui, p, &self.log_note);
                }
                super::divider(ui, p);
                ui.horizontal(|ui| {
                    if super::danger_button(ui, p, "恢复全部默认").clicked() {
                        self.reset_confirm = true;
                    }
                    if self.reset_confirm {
                        ui.label(
                            egui::RichText::new("确认清空全部设置？")
                                .size(fs::SMALL)
                                .color(p.warn),
                        );
                        if super::icon_button(ui, p, "确认").clicked() {
                            *settings = Settings::default();
                            settings.save();
                            crate::responsive::apply_zoom(ctx, settings);
                            self.reset_confirm = false;
                            theme_change = Some(settings.theme);
                            toast.show(ctx, ToastKind::Ok, "设置已恢复默认");
                        }
                        if super::icon_button(ui, p, "取消").clicked() {
                            self.reset_confirm = false;
                        }
                    }
                });
                super::divider(ui, p);
                super::section_title(ui, p, "版本更新");
                let (status, color) = match &self.update {
                    UpdateState::Idle => ("尚未检查更新".to_owned(), p.text_dim),
                    UpdateState::Checking => ("正在检查…".to_owned(), p.accent),
                    UpdateState::Latest => ("已是最新版本".to_owned(), p.green),
                    UpdateState::Available { tag, .. } => (format!("发现新版本 {tag}"), p.warn),
                    UpdateState::Downloading { tag } => (format!("正在下载更新 {tag}…"), p.accent),
                    UpdateState::Ready { tag, .. } => {
                        (format!("更新 {tag} 下载完成，可安装"), p.green)
                    }
                    UpdateState::Failed(e) => (format!("检查失败：{e}"), p.danger),
                };
                ui.horizontal_wrapped(|ui| {
                    super::chip(ui, p, &status, color);
                    if super::icon_button(ui, p, "检查更新").clicked() {
                        self.spawn_update_check();
                    }
                    if super::icon_button(ui, p, "打开发布页").clicked() {
                        run_command("cmd.exe", &["/c", "start", "", RELEASE_PAGE]);
                    }
                    let state = self.update.clone();
                    if let UpdateState::Available { url, tag, asset } = state {
                        match asset {
                            Some(asset_url) => {
                                if super::primary_button(ui, p, "下载并安装").clicked()
                                    && !matches!(self.update, UpdateState::Downloading { .. })
                                {
                                    crate::diag::log("update", &format!("开始下载更新 {tag}"));
                                    self.spawn_download(asset_url, tag);
                                }
                            }
                            None => {
                                if super::primary_button(ui, p, "打开下载页").clicked() {
                                    run_command("cmd.exe", &["/c", "start", "", &url]);
                                    toast.show(ctx, ToastKind::Info, "已打开下载页");
                                }
                            }
                        }
                    }
                    if let UpdateState::Ready { path, .. } = self.update.clone() {
                        if super::primary_button(ui, p, "立即安装并退出").clicked() {
                            match std::process::Command::new(&path).arg("/S").spawn() {
                                Ok(_) => {
                                    crate::diag::log("update", "启动安装包并退出当前程序");
                                    toast.show(ctx, ToastKind::Info, "安装程序已启动，正在退出…");
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                Err(e) => {
                                    toast.show(
                                        ctx,
                                        ToastKind::Err,
                                        format!("启动安装程序失败：{e}"),
                                    );
                                }
                            }
                        }
                    }
                });
                if matches!(
                    self.update,
                    UpdateState::Checking | UpdateState::Downloading { .. }
                ) {
                    self.poll_update(toast, ctx);
                    ctx.request_repaint_after(Duration::from_millis(250));
                }
            });
        });
        theme_change
    }

    fn spawn_update_check(&mut self) {
        self.update = UpdateState::Checking;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_latest_release());
        });
        self.update_rx = Some(rx);
    }

    /// 后台下载安装包（curl.exe），完成后进入「可安装」状态。
    fn spawn_download(&mut self, asset_url: String, tag: String) {
        self.update = UpdateState::Downloading { tag: tag.clone() };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let dir = std::env::temp_dir().join("haoyue-update");
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join(format!("haoyue-toolbox-Setup-{tag}.exe"));
            let ok = std::process::Command::new("curl.exe")
                .args(["-sL", "--max-time", "900", "-o"])
                .arg(&file)
                .arg(&asset_url)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let result = if ok
                && std::fs::metadata(&file)
                    .map(|m| m.len() > 100_000)
                    .unwrap_or(false)
            {
                Ok((tag, file.display().to_string()))
            } else {
                Err("下载更新失败，请打开发布页手动下载".to_owned())
            };
            let _ = tx.send(result);
        });
        self.download_rx = Some(rx);
    }

    /// 每帧轮询更新检查/下载结果（不阻塞 UI）。
    fn poll_update(&mut self, toast: &mut Toast, ctx: &egui::Context) {
        if let Some(rx) = &self.update_rx {
            match rx.try_recv() {
                Ok(result) => {
                    self.update = match result {
                        Ok(Some((tag, url, asset))) => UpdateState::Available { tag, url, asset },
                        Ok(None) => UpdateState::Latest,
                        Err(e) => UpdateState::Failed(e),
                    };
                    self.update_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update = UpdateState::Failed("检查线程异常退出".to_owned());
                    self.update_rx = None;
                }
            }
        }
        if let Some(rx) = &self.download_rx {
            match rx.try_recv() {
                Ok(Ok((tag, path))) => {
                    self.update = UpdateState::Ready { tag, path };
                    self.download_rx = None;
                }
                Ok(Err(e)) => {
                    self.update = UpdateState::Failed(e.clone());
                    self.download_rx = None;
                    toast.show(ctx, ToastKind::Err, e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update = UpdateState::Failed("下载线程异常退出".to_owned());
                    self.download_rx = None;
                }
            }
        }
    }
}

fn fetch_latest_release() -> Result<Option<UpdateInfo>, String> {
    let output = std::process::Command::new("curl.exe")
        .args(["-sL", "--max-time", "12", UPDATE_API])
        .output()
        .map_err(|e| format!("调用 curl 失败：{e}"))?;
    if !output.status.success() {
        return Err("网络请求失败".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| "返回内容不是有效的版本信息".to_owned())?;
    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim_start_matches('v')
        .to_owned();
    if tag.is_empty() {
        return Err("未取到版本号".to_owned());
    }
    let current = crate::assets::version();
    if !version_newer(&tag, current) {
        return Ok(None);
    }
    let url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(RELEASE_PAGE)
        .to_owned();
    // 原生版安装包资产：haoyue-toolbox-Setup-<ver>.exe
    let asset = json
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|a| {
                let name = a.get("name").and_then(|n| n.as_str()).unwrap_or_default();
                if name.starts_with("haoyue-toolbox-Setup-") && name.ends_with(".exe") {
                    a.get("browser_download_url")
                        .and_then(|u| u.as_str())
                        .map(|u| u.to_owned())
                } else {
                    None
                }
            })
        });
    Ok(Some((tag, url, asset)))
}

fn version_newer(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| p.trim().parse::<u32>().unwrap_or(0))
            .collect()
    };
    let (r, l) = (parse(remote), parse(local));
    for i in 0..r.len().max(l.len()) {
        let a = r.get(i).copied().unwrap_or(0);
        let b = l.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn run_command(exe: &str, args: &[&str]) {
    let _ = std::process::Command::new(exe).args(args).spawn();
}

/// 后台线程执行：节点连通性 + DNS 解析（全部完成后一次性回传）。
fn probe_all() -> (Vec<ProbeResult>, Vec<DnsResult>) {
    let mut probes = Vec::new();
    for (name, host, port) in PROBES {
        let started = Instant::now();
        let ok = (*host, *port)
            .to_socket_addrs()
            .ok()
            .and_then(|mut addrs| addrs.next())
            .and_then(|addr| TcpStream::connect_timeout(&addr, Duration::from_millis(2500)).ok())
            .is_some();
        probes.push(ProbeResult {
            name: (*name).to_owned(),
            target: format!("{host}:{port}"),
            ok,
            ms: started.elapsed().as_millis(),
        });
    }
    let mut dns = Vec::new();
    for domain in DNS_DOMAINS {
        let started = Instant::now();
        let res = (*domain, 443u16)
            .to_socket_addrs()
            .ok()
            .and_then(|mut a| a.next());
        dns.push(DnsResult {
            domain: (*domain).to_owned(),
            ok: res.is_some(),
            addr: res.map(|a| a.ip().to_string()).unwrap_or_default(),
            ms: started.elapsed().as_millis(),
        });
    }
    (probes, dns)
}

fn local_ipconfig() -> String {
    let mut text = String::new();
    if let Ok(mut child) = std::process::Command::new("ipconfig")
        .arg("/all")
        .stdout(std::process::Stdio::piped())
        .spawn()
    {
        if let Some(mut out) = child.stdout.take() {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            // ipconfig 输出为控制台代码页（中文 Windows 是 GBK），按系统代码页解码，
            // 否则中文字段会全部变成 U+FFFD（界面显示为 □□）。
            let decoded = crate::text_print::decode_gbk(&buf).replace('\u{FFFD}', "");
            text = decoded
                .lines()
                .filter(|l| {
                    l.contains("IPv4")
                        || l.contains("IP Address")
                        || l.contains("Physical")
                        || l.contains("DNS")
                        || l.contains("Adapter")
                        || l.contains("适配器")
                        || l.contains("以太网")
                        || l.contains("无线")
                        || l.contains("默认网关")
                        || l.contains("子网掩码")
                })
                .map(|l| l.trim_end())
                .collect::<Vec<_>>()
                .join("\n");
        }
        let _ = child.wait();
    }
    if text.trim().is_empty() {
        "（未读取到网卡信息）".to_owned()
    } else {
        text
    }
}

/// 打印机测试页（A4 300DPI 白底 + 居中标线）。
fn test_page() -> image::RgbaImage {
    let mut img = image::RgbaImage::from_pixel(2480, 3508, image::Rgba([255, 255, 255, 255]));
    let line = image::Rgba([30, 30, 30, 255]);
    // 顶部与底部标线
    for x in 200..2280 {
        img.put_pixel(x, 300, line);
        img.put_pixel(x, 3208, line);
    }
    for y in 200..3308 {
        img.put_pixel(200, y, line);
        img.put_pixel(2279, y, line);
    }
    // 中央十字
    for x in 1040..1440 {
        img.put_pixel(x, 1754, line);
    }
    for y in 1554..1954 {
        img.put_pixel(1240, y, line);
    }
    img
}
