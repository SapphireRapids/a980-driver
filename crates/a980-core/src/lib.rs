//! a980-core：达尔优 A980 系列鼠标（VID 0x260D）的 TG 协议核。
//!
//! 模块：
//! - [`tg`]：65 字节 HID Feature Report 帧格式与收发（GET 重试、SET 不重试，分包读写）
//! - [`hid`]：枚举 A980 系列接口、按经验排序、逐条探活连接、记住上次成功的接口
//! - [`proto`]：已验证命令的读/写封装与全量快照读取
//! - [`experiment`]：官方网页驱动里有、但未在本机真机验证过的写入（宏读写等）
//! - [`model`]：给界面用的状态快照结构
//! - [`tables`]：回报率映射、按键功能码表、灯效编号表等常量

pub mod experiment;
pub mod hid;
pub mod model;
pub mod proto;
pub mod tables;
pub mod tg;
