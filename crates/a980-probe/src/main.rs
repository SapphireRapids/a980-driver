//! 命令行探针：不弹窗口，把一次全量读取的快照打成 JSON 打到标准输出。
//!
//! ```text
//! a980-probe            连上读一遍（漂亮 JSON）
//! a980-probe -j         紧凑 JSON
//! a980-probe -f         忘掉上次的接口，重新全量探测
//! a980-probe --scan     列出所有候选接口并各问一次 getFw
//! a980-probe --verify   写路径自检：读到的值原样写回再读回比对（不改设置）
//! a980-probe --verify-json <path>  同上，并把结果写成 JSON
//! a980-probe --do <class> <cmd> <size> [payload hex...]   原始收发展示
//! a980-probe --pr <profile> <class> <cmd> <size> [payload hex...]
//! a980-probe --btnset <键号> <功能码> [d0..d4]
//! a980-probe --macro-list               列出宏（编号、名字、长度）
//! a980-probe --macro-get <id>           打印宏原始数据 hex
//! a980-probe --macro-set <id> <name> <hex data>   实验性：写宏并读回校验
//! a980-probe --experimental <op> ...    其它实验性写入（见 --help）
//! ```

use a980_core::{experiment, hid, proto, tg};
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let compact = args.iter().any(|a| a == "-j" || a == "--json");
    let fresh = args.iter().any(|a| a == "-f" || a == "--fresh");
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
        return;
    }
    if args.iter().any(|a| a == "--scan") {
        scan();
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--do") {
        do_cmd(&args[i + 1..]);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--pr") {
        pr_cmd(&args[i + 1..]);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--btnset") {
        btn_set(&args[i + 1..]);
        return;
    }
    if args.iter().any(|a| a == "--macro-list") {
        with_mouse(|t, _m| {
            let ids = proto::macro_ids(t).unwrap_or_default();
            for id in ids {
                let name = proto::macro_name(t, id).unwrap_or_default();
                let size = proto::macro_size(t, id).unwrap_or(0);
                println!("宏 {}  {:?}  {} 字节", id, name, size);
            }
        });
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--macro-get") {
        let id = args.get(i + 1).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
        with_mouse(|t, _m| match proto::macro_data(t, id) {
            Ok(d) => println!("宏 {}: {} 字节\n{}", id, d.len(), hex_lines(&d)),
            Err(e) => println!("读宏 {} 失败：{}", id, e),
        });
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--macro-set") {
        let id = args.get(i + 1).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
        let name = args.get(i + 2).cloned().unwrap_or_else(|| format!("Macro {}", id));
        let data: Vec<u8> = args.get(i + 3).map(|s| from_hex(s)).unwrap_or_default();
        with_mouse(|t, _m| match experiment::write_macro_verified(t, id, &name, &data) {
            Ok(()) => println!("宏 {} 写入并读回一致（{} 字节）", id, data.len()),
            Err(e) => println!("宏 {} 写入失败：{}", id, e),
        });
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--macro-del") {
        let id = args.get(i + 1).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0);
        with_mouse(|t, _m| match experiment::delete_macro_verified(t, id) {
            Ok(()) => println!("宏 {} 已删除并确认不在列表里", id),
            Err(e) => println!("宏 {} 删除失败：{}", id, e),
        });
        return;
    }
    let verify = args.iter().any(|a| a == "--verify" || a == "--verify-write");
    let verify_json = args.iter().position(|a| a == "--verify-json").and_then(|i| args.get(i + 1).cloned());

    let mut log: Vec<String> = Vec::new();
    let last = if fresh { None } else { hid::load_last_path() };
    eprintln!("上次成功的接口：{}", last.as_deref().unwrap_or("（没记过，全量探测）"));

    let m = match hid::try_connect(&mut log, last) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("连不上：{}", e);
            dump(&log);
            if let Some(p) = verify_json {
                let out = json!({"passed": false, "reason": "device-not-found", "failed": 0, "skipped": 0, "items": []});
                let _ = std::fs::write(&p, serde_json::to_string_pretty(&out).unwrap_or_default());
            }
            std::process::exit(2);
        }
    };
    eprintln!("用 {} 通讯（PID {:04X}）", m.tag, m.pid);
    hid::save_last_path(&m.path);

    if verify {
        let r = verify_writes(&m);
        if let Some(p) = verify_json {
            let out = json!({
                "passed": r.fail == 0 && r.skip == 0,
                "failed": r.fail,
                "skipped": r.skip,
                "total": r.items.len(),
                "items": r.items,
            });
            let _ = std::fs::write(&p, serde_json::to_string_pretty(&out).unwrap_or_default());
            eprintln!("结果已写入 {}", p);
        }
        std::process::exit(if r.fail == 0 { 0 } else { 1 });
    }

    let snap = proto::read_all(&m.tg(), &m.tag, m.pid, &mut log);
    if compact {
        println!("{}", serde_json::to_string(&snap).unwrap_or_default());
    } else {
        println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_default());
    }
    dump(&log);
}

fn help() {
    println!(
        "a980-probe —— 达尔优 A980 系列 命令行探针\n\
         \n\
         用法：\n\
           a980-probe [-j] [-f]            连接并全量读取，输出 JSON 快照\n\
           a980-probe --verify [--verify-json <file>]  写路径自检（原值写回 + 读回比对）\n\
           a980-probe --scan               枚举所有 A980 系列接口并各问一次 getFw\n\
           a980-probe --do <class> <cmd> <size> [payload...]   发一帧并打印原始回报（十六进制）\n\
           a980-probe --pr <profile> <class> <cmd> <size> [payload...]\n\
           a980-probe --btnset <键号> <功能码> [d0..d4]  改按键并连读三次\n\
           a980-probe --macro-list         列出宏（编号、名字、长度）\n\
           a980-probe --macro-get <id>     读宏原始数据\n\
           a980-probe --macro-set <id> <name> <hex 数据>   实验性：写宏并读回校验\n\
         \n\
         选项：-j/--json 紧凑 JSON，-f/--fresh 忘记上次接口重新探测"
    );
}

fn with_mouse(f: impl FnOnce(&tg::Tg, &hid::Mouse)) {
    let mut log = Vec::new();
    match hid::try_connect(&mut log, hid::load_last_path()) {
        Ok(m) => {
            hid::save_last_path(&m.path);
            let t = m.tg();
            f(&t, &m);
        }
        Err(e) => {
            eprintln!("连不上：{}", e);
            dump(&log);
            std::process::exit(2);
        }
    }
}

fn dump(log: &[String]) {
    for l in log {
        eprintln!("[log] {}", l);
    }
}

struct VerifyResult {
    fail: usize,
    skip: usize,
    items: Vec<serde_json::Value>,
}

/// 写路径自检。
///
/// 每条写命令都把刚读到的值原样写回去，再读一遍比对。写进去的是原值，等于什么都没改，
/// 但固件认不认这个请求帧（状态字节对不对）、写进去和读回来一不一致，就都验掉了。
fn verify_writes(m: &hid::Mouse) -> VerifyResult {
    let t = m.tg();
    let t = &t;
    let mut fail = 0usize;
    let mut skip = 0usize;
    let mut items: Vec<serde_json::Value> = Vec::new();

    /// 读→原样写回→再读→比对。读不到就跳过（不是写路径的错）。
    fn rt<T, R, W>(
        name: &str,
        read: R,
        write: W,
        fail: &mut usize,
        skip: &mut usize,
        items: &mut Vec<serde_json::Value>,
    ) where
        T: PartialEq + std::fmt::Debug,
        R: Fn() -> Result<T, String>,
        W: Fn(&T) -> Result<(), String>,
    {
        let v = match read() {
            Ok(v) => v,
            Err(e) => {
                println!("SKIP {} 读不到：{}", name, e);
                items.push(json!({"name": name, "status": "skip", "detail": e}));
                *skip += 1;
                return;
            }
        };
        if let Err(e) = write(&v) {
            println!("FAIL {} 写入被拒：{}（原值 {:?}）", name, e, v);
            items.push(json!({"name": name, "status": "fail", "detail": format!("写入被拒：{e}")}));
            *fail += 1;
            return;
        }
        match read() {
            Ok(after) if after == v => {
                println!("OK   {} = {:?}", name, v);
                items.push(json!({"name": name, "status": "ok", "value": format!("{v:?}")}));
            }
            Ok(after) => {
                println!("FAIL {} 写 {:?} 读回 {:?}", name, v, after);
                items.push(json!({"name": name, "status": "fail", "detail": format!("写 {v:?} 读回 {after:?}")}));
                *fail += 1;
            }
            Err(e) => {
                println!("FAIL {} 写后读不回：{}", name, e);
                items.push(json!({"name": name, "status": "fail", "detail": format!("写后读不回：{e}")}));
                *fail += 1;
            }
        }
    }

    println!("== 写路径自检：读到的值原样写回，不改任何设置 ==");

    // DPI 和灯效都按档存，自检跟着当前活动档走
    let pf = proto::active_profile(t).unwrap_or(0);
    println!("（当前活动配置档 {}）", pf);

    rt("屏幕语言", || proto::lcd_lang(t), |v| proto::set_lcd_lang(t, *v), &mut fail, &mut skip, &mut items);

    let sid = match proto::sensor(t) {
        Ok(s) => s.id,
        Err(e) => {
            println!("SKIP 传感器读不到：{}", e);
            items.push(json!({"name": "传感器", "status": "skip", "detail": e}));
            skip += 1;
            0
        }
    };
    rt(
        "DPI 档位",
        || proto::dpi_cfg(t, pf, sid),
        |d| proto::set_dpi(t, pf, sid, d.stage as u8, &d.x, &d.y),
        &mut fail,
        &mut skip,
        &mut items,
    );
    rt("回报率", || proto::polling(t), |p| proto::set_polling(t, p.usb, p.rate), &mut fail, &mut skip, &mut items);
    rt(
        "当前配置",
        || proto::active_profile(t),
        |v| proto::set_active_profile(t, *v),
        &mut fail,
        &mut skip,
        &mut items,
    );

    match proto::led_ids(t) {
        Ok(ids) => {
            for rg in ids {
                rt(
                    &format!("灯区 {} 灯效", rg),
                    || proto::led_effect(t, pf, rg),
                    |e| proto::set_led_effect(t, pf, rg, e),
                    &mut fail,
                    &mut skip,
                    &mut items,
                );
                rt(
                    &format!("灯区 {} 亮度", rg),
                    || proto::led_bright(t, pf, rg),
                    |b| proto::set_led_bright(t, pf, rg, *b),
                    &mut fail,
                    &mut skip,
                    &mut items,
                );
            }
        }
        Err(e) => {
            println!("SKIP 灯区列表读不到：{}", e);
            items.push(json!({"name": "灯区列表", "status": "skip", "detail": e}));
            skip += 1;
        }
    }

    match proto::button_ids(t) {
        Ok(ids) => {
            for k in ids {
                rt(
                    &format!("按键 {}", k),
                    || proto::button_assign(t, k),
                    |b| proto::set_button_assign(t, k, b.code, &b.data),
                    &mut fail,
                    &mut skip,
                    &mut items,
                );
            }
        }
        Err(e) => {
            println!("SKIP 按键列表读不到：{}", e);
            items.push(json!({"name": "按键列表", "status": "skip", "detail": e}));
            skip += 1;
        }
    }

    println!("== 自检结束：{} 项失败，{} 项跳过 ==", fail, skip);
    VerifyResult { fail, skip, items }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect::<Vec<_>>().join(" ")
}

fn hex_lines(b: &[u8]) -> String {
    b.chunks(16).map(hex).collect::<Vec<_>>().join("\n")
}

fn from_hex(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..clean.len() / 2)
        .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// 扫描模式：每条接口都问一次 getFw，把整帧打出来。只读不写。
fn scan() {
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("HID 初始化失败：{}", e);
            std::process::exit(2);
        }
    };
    for c in hid::candidates(&api) {
        println!("=== {}  路径 {}", c.tag(), c.path);
        let cs = match std::ffi::CString::new(c.path.clone()) {
            Ok(cs) => cs,
            Err(_) => continue,
        };
        let dev = match api.open_path(cs.as_c_str()) {
            Ok(d) => d,
            Err(e) => {
                println!("    打不开：{}", e);
                continue;
            }
        };
        let out = tg::Tg::frame(tg::CLS_DEV, tg::GET, 0, 0, &[]);
        if let Err(e) = dev.send_feature_report(&out) {
            println!("    发送失败：{}", e);
            continue;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
        let mut buf = [0u8; tg::REPORT];
        for i in 0..3 {
            buf[0] = 0;
            match dev.get_feature_report(&mut buf) {
                Ok(n) => println!("    第{}次回报 {} 字节：{}", i + 1, n, hex(&buf)),
                Err(e) => println!("    第{}次读取失败：{}", i + 1, e),
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }
}

/// 带 profile 的手工读：probe --pr <profile> <class> <cmd> <size> [payload...]
fn pr_cmd(rest: &[String]) {
    let num = |s: &str| u8::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    if rest.len() < 4 {
        eprintln!("用法：a980-probe --pr <profile> <class> <cmd> <size> [payload...]");
        std::process::exit(2);
    }
    let profile = num(&rest[0]);
    let cls = num(&rest[1]);
    let cmd = num(&rest[2]);
    let size = num(&rest[3]);
    let payload: Vec<u8> = rest[4..].iter().map(|s| num(s)).collect();

    with_mouse(|t, _m| {
        println!("profile {} class {} cmd 0x{:02X} size {} payload {}", profile, cls, cmd, size, hex(&payload));
        match t.xchg(cls, cmd, size, profile, &payload) {
            Ok(r) => println!("  {}", hex(&r.0)),
            Err(e) => println!("  失败：{}", e),
        }
    });
}

/// 手工发一条：probe --do <class> <cmd> <size> [payload...]
fn do_cmd(rest: &[String]) {
    let num = |s: &str| u8::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    if rest.len() < 3 {
        eprintln!("用法：a980-probe --do <class> <cmd> <size> [payload...]");
        std::process::exit(2);
    }
    let cls = num(&rest[0]);
    let cmd = num(&rest[1]);
    let size = num(&rest[2]);
    let payload: Vec<u8> = rest[3..].iter().map(|s| num(s)).collect();

    let mut log = Vec::new();
    let m = match hid::try_connect(&mut log, hid::load_last_path()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("连不上：{}", e);
            dump(&log);
            std::process::exit(2);
        }
    };
    println!("请求 class {} cmd 0x{:02X} size {} payload {}", cls, cmd, size, hex(&payload));
    let out = tg::Tg::frame(cls, cmd, size, 0, &payload);
    if let Err(e) = m.dev.send_feature_report(&out) {
        println!("发送失败：{}", e);
        return;
    }
    std::thread::sleep(std::time::Duration::from_millis(25));
    let mut buf = [0u8; tg::REPORT];
    for i in 0..4 {
        buf[0] = 0;
        match m.dev.get_feature_report(&mut buf) {
            Ok(n) => println!("应答（第{}次，{} 字节）：{}", i + 1, n, hex(&buf)),
            Err(e) => println!("读取失败：{}", e),
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
}

/// 复刻界面"改按键"那一步：probe --btnset <键号> <功能码> [参数字节...]
fn btn_set(rest: &[String]) {
    let num = |s: &str| u8::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0);
    if rest.len() < 2 {
        eprintln!("用法：a980-probe --btnset <键号> <功能码> [d0..d4]");
        std::process::exit(2);
    }
    let k = num(&rest[0]);
    let code = num(&rest[1]);
    let mut data: Vec<u8> = rest[2..].iter().map(|s| num(s)).collect();
    data.resize(5, 0);
    data.truncate(5);

    with_mouse(|t, _m| {
        println!("改按键 {}：功能 {} 参数 {:?}", k, code, data);
        match proto::button_assign(t, k) {
            Ok(b) => println!("  改之前：功能 {} 参数 {:?}", b.code, b.data),
            Err(e) => println!("  改之前读不到：{}", e),
        }
        if let Err(e) = proto::set_button_assign(t, k, code, &data) {
            println!("  写入被拒：{}", e);
            return;
        }
        println!("  写命令已答成功");
        for i in 0..3 {
            match t.xchg(tg::CLS_BTN, 3 | tg::GET, 8, 0, &[0, k]) {
                Ok(r) => {
                    let c = r.u8(2);
                    let d = r.slice(3, 8);
                    let verdict = if c == code && d == data { "一致" } else { "不一致" };
                    println!("  回读第{}次：功能 {} 参数 {:?} <== {}", i + 1, c, d, verdict);
                    println!("    原帧 {}", hex(&r.0));
                }
                Err(e) => println!("  回读第{}次失败：{}", i + 1, e),
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
}
