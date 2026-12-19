//! WakeUp 分享口令协议(data/jw/ 三件套, 归 core-4: 课程数据格式)。
//! 证据基线: b356e2349 WakeUpShareProtocol.kt / WakeUpV6170Crypto.kt /
//! WakeUpShareClient.kt(纯函数层)。网络层(两段 POST)属应用层, 本 crate 只落纯函数。

pub mod compat;
pub mod crypto;
pub mod protocol;
