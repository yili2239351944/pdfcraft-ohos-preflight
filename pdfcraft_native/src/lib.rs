//! M1: 最小 Rust Ability 入口——验证 openharmony-ability 生命周期在设备上跑通。
//! 验收标准：HAP 启动后 hilog 出现 "m1:" 前缀日志。

use ohos_hilog_binding::hilog_info;
use openharmony_ability::OpenHarmonyApp;
use openharmony_ability_derive::ability;

#[ability]
fn openharmony_app(app: OpenHarmonyApp) {
    hilog_info!("m1: pdfcraft_native ability entry alive".to_string().as_str());

    app.run_loop(move |event| {
        // 照抄官方 README 的最小事件循环：每个生命周期事件打一条日志
        hilog_info!(format!("m1: event: {:?}", event.as_str()).as_str());
    });
}
