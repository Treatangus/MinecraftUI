/** UIKit 与 Rust 的桥接接口。所有借用宿主句柄的调用均在主线程执行。 */
#ifndef MINECRAFTUI_GALLERY_BRIDGE_H
#define MINECRAFTUI_GALLERY_BRIDGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/** 单个视图持有的窗口和渲染器，内部状态由 Rust 管理。 */
typedef struct MinecraftUIHost MinecraftUIHost;
/** 让主线程为当前视图请求重绘，回调期间借用注册时传入的上下文。 */
typedef void (*MinecraftUIWakeFrame)(void * _Nullable context);
/** 创建独立宿主，失败时返回空指针。 */
MinecraftUIHost * _Nullable minecraftui_ios_create(void);
/** 释放宿主。调用前应注销回调并结束对该句柄的所有借用。 */
void minecraftui_ios_destroy(MinecraftUIHost * _Nonnull host);
/** 注册帧唤醒回调，传入空回调可注销。上下文应在注销前保持有效。 */
void minecraftui_ios_set_frame_waker(MinecraftUIHost * _Nonnull host,
                                    MinecraftUIWakeFrame _Nullable callback,
                                    void * _Nullable context);
/** 按 UTF-8 字节长度传入系统首选语言标签。 */
void minecraftui_ios_set_locale(MinecraftUIHost * _Nonnull host,
                                const uint8_t * _Nonnull tag, size_t length);
/** 传入字体相对系统标准字号的缩放倍数。 */
void minecraftui_ios_set_font_scale(MinecraftUIHost * _Nonnull host, float scale);
/** 将当前绘制命令写入调用方提供的 RGBA 缓冲区，行跨度和容量以字节为单位。 */
bool minecraftui_ios_draw(MinecraftUIHost * _Nonnull host, uint8_t * _Nonnull pixels,
                          size_t width, size_t height, size_t row_bytes, size_t capacity,
                          float scale);
/** 按毫秒时间戳推进状态并绘制一帧，通过 animated 告知调用方是否还有后续帧。 */
bool minecraftui_ios_render(MinecraftUIHost * _Nonnull host, uint8_t * _Nonnull pixels,
                            size_t width, size_t height, size_t row_bytes, size_t capacity,
                            float scale, uint64_t now, bool * _Nonnull animated);
/** 转交指针阶段和视图内的逻辑坐标，touch 表示直接触摸。 */
bool minecraftui_ios_pointer(MinecraftUIHost * _Nonnull host, uint8_t kind, float x, float y,
                             uint64_t now, bool touch);
/** 按约定键码转交硬件按键，返回场景是否已处理。 */
bool minecraftui_ios_key(MinecraftUIHost * _Nonnull host, uint8_t kind, uint64_t now);
/** 查询当前焦点是否需要原生输入法。 */
bool minecraftui_ios_accepts_text(MinecraftUIHost * _Nonnull host);
/** 向编辑器提交已确认的 UTF-8 文本，length 为字节数。 */
bool minecraftui_ios_input_text(MinecraftUIHost * _Nonnull host, const uint8_t * _Nonnull text,
                                size_t length, uint64_t now);
/** 按单调时钟的毫秒时间戳推进窗口状态。 */
bool minecraftui_ios_tick(MinecraftUIHost * _Nonnull host, uint64_t now);
/** 返回下一帧等待的毫秒数。零表示立即继续，负数表示无需唤醒。 */
int64_t minecraftui_ios_frame_delay(MinecraftUIHost * _Nonnull host);
/** 取走待播放音效。低字节为编号，高字节为音量百分比，零表示没有音效。 */
uint16_t minecraftui_ios_take_sound(MinecraftUIHost * _Nonnull host);
/** 在视图暂停或系统内存紧张时释放可重建的缓存。 */
void minecraftui_ios_trim(MinecraftUIHost * _Nonnull host);
/** 返回 Rust 持有的 WAV 数据并写回字节数，调用方无需释放。 */
const uint8_t * _Nullable minecraftui_ios_sound_wave(uint8_t kind, size_t * _Nonnull length);

#endif
