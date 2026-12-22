//! 后台任务：把耗时工作（模型推理、批量转码）放到工作线程，UI 只轮询结果。
//!
//! `JobCtx` 提供进度计数与取消令牌，工作闭包按需检查，UI 通过 [`Job::progress`] 显示进度条。

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// 共享的任务进度与取消令牌（可克隆传入工作线程）。
#[derive(Clone, Default)]
pub struct JobCtx {
    done: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
}

impl JobCtx {
    /// 设置总工作量（文件数 / 页数等）。
    pub fn set_total(&self, n: usize) {
        self.total.store(n, Ordering::Relaxed);
    }

    /// 完成一项。
    pub fn inc(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// 增加已完成数量（批量并行后统一累加）。
    pub fn add_done(&self, n: usize) {
        self.done.fetch_add(n, Ordering::Relaxed);
    }

    /// 是否已请求取消。
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// 请求取消（UI 点击「取消」或程序内部中断）。
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// 单个后台任务句柄。
pub struct Job<T> {
    rx: Receiver<T>,
    pub label: String,
    finished: bool,
    /// 用于进度条动画（egui 时间轴）。
    pub started: f64,
    ctx: JobCtx,
}

impl<T: Send + 'static> Job<T> {
    /// 启动任务（无进度，向后兼容）：`work` 在工作线程执行，返回值由 [`Job::poll`] 取回。
    pub fn spawn(
        label: impl Into<String>,
        now: f64,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Self {
        Self::spawn_ctx(label, now, 0, move |_| work())
    }

    /// 启动带进度与取消的任务。
    pub fn spawn_ctx(
        label: impl Into<String>,
        now: f64,
        total: usize,
        work: impl FnOnce(JobCtx) -> T + Send + 'static,
    ) -> Self {
        let (tx, rx) = channel();
        let ctx = JobCtx::default();
        ctx.set_total(total);
        let worker_ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work(worker_ctx));
        });
        Self {
            rx,
            label: label.into(),
            finished: false,
            started: now,
            ctx,
        }
    }

    /// 非阻塞取结果：未完成返回 `None`。
    pub fn poll(&mut self) -> Option<T> {
        if self.finished {
            return None;
        }
        match self.rx.try_recv() {
            Ok(v) => {
                self.finished = true;
                crate::diag::log(
                    "task",
                    &format!(
                        "{} 完成，用时 {:.1}s",
                        self.label,
                        now_secs() - self.started
                    ),
                );
                Some(v)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.finished = true;
                None
            }
        }
    }

    /// 当前进度 0..=1（未知总量时为 None）。
    pub fn progress(&self) -> Option<f32> {
        let total = self.ctx.total.load(Ordering::Relaxed);
        if total == 0 {
            return None;
        }
        let done = self.ctx.done.load(Ordering::Relaxed).min(total);
        Some(done as f32 / total as f32)
    }

    /// 已完成数量与总数。
    pub fn counts(&self) -> (usize, usize) {
        (
            self.ctx.done.load(Ordering::Relaxed),
            self.ctx.total.load(Ordering::Relaxed),
        )
    }

    /// 是否已请求取消。
    pub fn is_cancelled(&self) -> bool {
        self.ctx.cancelled()
    }

    /// 请求取消。
    pub fn cancel(&self) {
        self.ctx.cancel();
    }

    /// 状态行文案：标签 + 已完成/总数 + 百分比。
    pub fn status_text(&self, idle: &str) -> String {
        let (done, total) = self.counts();
        if total == 0 {
            return idle.to_owned();
        }
        if self.is_cancelled() {
            return format!("{}：正在取消…（{done}/{total}）", self.label);
        }
        format!(
            "{}：{done}/{total}（{:.0}%）",
            self.label,
            done as f32 / total as f32 * 100.0
        )
    }
}

/// 秒表（用于「已用时」提示）。
pub fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 分块并行处理：块内并行、块间检查取消并累加进度（保持输入顺序）。
pub fn parallel_chunks<T, R, F>(items: &[T], ctx: &JobCtx, f: F) -> (Vec<R>, bool)
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    use rayon::prelude::*;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8);
    let chunk = (threads * 2).max(1);
    let mut out = Vec::with_capacity(items.len());
    let mut cancelled = false;
    for part in items.chunks(chunk) {
        if ctx.cancelled() {
            cancelled = true;
            break;
        }
        let results: Vec<R> = part.par_iter().map(&f).collect();
        ctx.add_done(part.len());
        out.extend(results);
    }
    (out, cancelled)
}
