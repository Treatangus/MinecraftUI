/*! 一次宿主提交的结果与唤醒计划。界面空闲和临时丢帧需要区别处理。 */

/** 提交阶段独立于绘制命令，可用来判断是否需要更新宿主的呈现记录。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStatus {
    /** 本帧已交付显示目标。 */
    Presented,
    /** 发生暂时性失败，宿主应按所给延迟补画。 */
    Retry,
    /** 不可恢复或已用尽本轮重试次数。 */
    Failed,
    /** 窗口暂挂，不主动继续提交。 */
    Suspended,
}

/** 下一次唤醒相对本帧的时间。None 表示等待输入或表面重新可用。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameReport {
    /** 本次提交的实际结果。 */
    pub status: FrameStatus,
    /** 距离下一次刷新所需的毫秒数，空值表示等待外部唤醒。 */
    pub next_frame_ms: Option<u64>,
}

/** 短暂失效时允许补画三次，持续失效则等待宿主恢复事件，避免忙循环。 */
#[derive(Default)]
pub struct FrameSchedule {
    /** 本轮连续失败后已安排的重试次数。 */
    retries: u8,
}

impl FrameSchedule {
    /** 成功呈现后重置重试计数并保留动画唤醒要求。 */
    pub fn presented(&mut self, next_frame_ms: Option<u64>) -> FrameReport {
        self.retries = 0;
        FrameReport {
            status: FrameStatus::Presented,
            next_frame_ms,
        }
    }

    /** 可恢复故障按有限退避安排补画，耗尽后停止主动重试。 */
    pub fn failed(&mut self, temporary: bool) -> FrameReport {
        if temporary && self.retries < 3 {
            let delay = 16u64 << self.retries;
            self.retries += 1;
            FrameReport {
                status: FrameStatus::Retry,
                next_frame_ms: Some(delay),
            }
        } else {
            FrameReport {
                status: FrameStatus::Failed,
                next_frame_ms: None,
            }
        }
    }

    /** 停止安排新帧并清空旧表面的重试计数。 */
    pub fn suspend(&mut self) -> FrameReport {
        self.retries = 0;
        FrameReport {
            status: FrameStatus::Suspended,
            next_frame_ms: None,
        }
    }
}

/** 验证帧提交失败后的重试预算。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 检查重试次数有上限且成功提交或恢复后重置。 */
    #[test]
    fn retry_is_bounded_and_success_or_resume_resets_budget() {
        let mut schedule = FrameSchedule::default();
        for expected in [16, 32, 64] {
            assert_eq!(
                schedule.failed(true),
                FrameReport {
                    status: FrameStatus::Retry,
                    next_frame_ms: Some(expected)
                }
            );
        }
        assert_eq!(schedule.failed(true).status, FrameStatus::Failed);
        assert_eq!(schedule.presented(None).status, FrameStatus::Presented);
        assert_eq!(schedule.failed(true).next_frame_ms, Some(16));
        assert_eq!(schedule.failed(false).next_frame_ms, None);
        assert_eq!(schedule.suspend().status, FrameStatus::Suspended);
        assert_eq!(schedule.failed(true).next_frame_ms, Some(16));
    }
}
