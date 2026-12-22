//! 后台任务：把耗时工作（模型推理、批量转码）放到工作线程，UI 只轮询结果。

use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// 单个后台任务句柄。
pub struct Job<T> {
    rx: Receiver<T>,
    pub label: String,
    finished: bool,
    /// 用于进度条动画（egui 时间轴）。
    pub started: f64,
}

impl<T: Send + 'static> Job<T> {
    /// 启动任务：`work` 在工作线程执行，返回值由 [`Job::poll`] 取回。
    pub fn spawn(label: impl Into<String>, now: f64, work: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        Self {
            rx,
            label: label.into(),
            finished: false,
            started: now,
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
}

/// 秒表（用于「已用时」提示）。
pub fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}
