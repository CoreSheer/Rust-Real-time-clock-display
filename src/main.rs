slint::include_modules!();

use chrono::{DateTime, Local, Utc};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn get_system_timezone() -> String {
    let now = Local::now();
    let offset = now.offset();
    format!("{:?}", offset)
}

fn synchronize_time_with_network() -> Result<DateTime<Utc>, Box<dyn std::error::Error>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(3))
        .user_agent("Mozilla/5.0")
        .build()?;

    let http_apis = vec![
        "https://www.baidu.com",
        "https://www.google.com",
        "https://www.microsoft.com",
    ];

    for url in http_apis {
        match client.get(url).send() {
            Ok(response) => {
                if response.status().is_success() {
                    if let Some(date_header) = response.headers().get("date") {
                        if let Ok(date_str) = date_header.to_str() {
                            if let Ok(dt) = DateTime::parse_from_rfc2822(date_str) {
                                return Ok(dt.with_timezone(&Utc));
                            }
                        }
                    }
                }
            }
            Err(_) => continue,
        }
    }

    Err("无法连接到网络时间服务".into())
}

fn main() {
    let app = MainWindow::new().unwrap();

    let stopwatch_elapsed = Arc::new(Mutex::new(Duration::new(0, 0)));
    let stopwatch_running = Arc::new(Mutex::new(false));
    let stopwatch_start = Arc::new(Mutex::new(Instant::now()));

    let countdown_total = Arc::new(Mutex::new(0u64));
    let countdown_running = Arc::new(Mutex::new(false));
    let countdown_start = Arc::new(Mutex::new(Instant::now()));

    let clock_timer_running = Arc::new(Mutex::new(false));

    app.global::<Logic>().on_get_local_time(move || {
        let now = Local::now();
        now.format("%Y-%m-%d %H:%M:%S").to_string().into()
    });

    app.global::<Logic>().on_get_beijing_time(move || {
        let now = Local::now();
        let beijing = now.with_timezone(&chrono_tz::Asia::Shanghai);
        beijing.format("%Y-%m-%d %H:%M:%S").to_string().into()
    });

    app.global::<Logic>().on_get_utc_time(move || {
        let now = Utc::now();
        now.format("%Y-%m-%d %H:%M:%S").to_string().into()
    });

    app.global::<Logic>()
        .on_get_timezone(move || get_system_timezone().into());

    app.global::<Logic>().on_get_weekday(move || {
        let now = Local::now();
        now.format("%A").to_string().into()
    });

    let app_weak_sync = app.as_weak();
    app.global::<Logic>().on_network_sync(move || {
        match synchronize_time_with_network() {
            Ok(network_time) => {
                let local_time = Local::now();
                let diff = local_time.with_timezone(&Utc) - network_time;
                
                let diff_secs = diff.num_seconds();
                let result = if diff_secs.abs() > 0 {
                    format!(
                        "网络时间校准成功！\n\n网络时间: {}\n本地时间: {}\n\n时差: {} 秒\n建议: 您的本地时间可能需要校准",
                        network_time.format("%Y-%m-%d %H:%M:%S UTC"),
                        local_time.with_timezone(&Utc).format("%Y-%m-%d %H:%M:%S UTC"),
                        diff_secs
                    )
                } else {
                    format!(
                        "网络时间校准成功！\n\n网络时间: {}\n本地时间: {}\n\n时差: 0 秒 (时间准确)",
                        network_time.format("%Y-%m-%d %H:%M:%S UTC"),
                        local_time.with_timezone(&Utc).format("%Y-%m-%d %H:%M:%S UTC")
                    )
                };
                result.into()
            }
            Err(e) => {
                format!("网络时间校准失败: {}\n\n可能需要VPN或检查网络连接", e).into()
            }
        }
    });

    let clock_running_start = clock_timer_running.clone();
    app.on_start_clock(move || {
        *clock_running_start.lock().unwrap() = true;
    });

    let clock_running_stop = clock_timer_running.clone();
    app.on_stop_clock(move || {
        *clock_running_stop.lock().unwrap() = false;
    });

    let app_weak_sw_toggle = app.as_weak();
    let sw_elapsed = stopwatch_elapsed.clone();
    let sw_running = stopwatch_running.clone();
    let sw_start = stopwatch_start.clone();
    app.on_stopwatch_toggle(move || {
        let mut running = sw_running.lock().unwrap();
        let mut elapsed = sw_elapsed.lock().unwrap();
        let mut start = sw_start.lock().unwrap();

        if *running {
            *elapsed += start.elapsed();
            *running = false;
            if let Some(app) = app_weak_sw_toggle.upgrade() {
                app.set_stopwatch_running(false);
                app.set_stopwatch_status("已暂停".into());
            }
        } else {
            *start = Instant::now();
            *running = true;
            if let Some(app) = app_weak_sw_toggle.upgrade() {
                app.set_stopwatch_running(true);
                app.set_stopwatch_status("运行中".into());
            }
        }
    });

    let app_weak_sw_reset = app.as_weak();
    let sw_elapsed_r = stopwatch_elapsed.clone();
    let sw_running_r = stopwatch_running.clone();
    app.on_stopwatch_reset(move || {
        let mut elapsed = sw_elapsed_r.lock().unwrap();
        let mut running = sw_running_r.lock().unwrap();
        *elapsed = Duration::new(0, 0);
        *running = false;
        if let Some(app) = app_weak_sw_reset.upgrade() {
            app.set_stopwatch_running(false);
            app.set_stopwatch_status("已暂停".into());
            app.set_stopwatch_time("00:00:00".into());
            app.set_stopwatch_ms("000".into());
        }
    });

    let app_weak_cd_start = app.as_weak();
    let cd_total = countdown_total.clone();
    let cd_running_s = countdown_running.clone();
    let cd_start = countdown_start.clone();
    app.on_countdown_start(move || {
        if let Some(app) = app_weak_cd_start.upgrade() {
            let input: String = app.get_countdown_input().into();
            if let Ok(minutes) = input.trim().parse::<u64>() {
                let total_secs = minutes * 60;
                *cd_total.lock().unwrap() = total_secs;
                *cd_running_s.lock().unwrap() = true;
                *cd_start.lock().unwrap() = Instant::now();
                app.set_countdown_running(true);
            }
        }
    });

    let app_weak_cd_pause = app.as_weak();
    let cd_running_p = countdown_running.clone();
    app.on_countdown_pause(move || {
        *cd_running_p.lock().unwrap() = false;
        if let Some(app) = app_weak_cd_pause.upgrade() {
            app.set_countdown_running(false);
        }
    });

    let app_weak_cd_reset = app.as_weak();
    let cd_total_r = countdown_total.clone();
    let cd_running_r = countdown_running.clone();
    app.on_countdown_reset(move || {
        *cd_total_r.lock().unwrap() = 0;
        *cd_running_r.lock().unwrap() = false;
        if let Some(app) = app_weak_cd_reset.upgrade() {
            app.set_countdown_running(false);
            app.set_countdown_time("00:00".into());
        }
    });

    let timer_app = app.as_weak();
    let timer_clock_running = clock_timer_running.clone();
    let timer_sw_elapsed = stopwatch_elapsed.clone();
    let timer_sw_running = stopwatch_running.clone();
    let timer_sw_start = stopwatch_start.clone();
    let timer_cd_total = countdown_total.clone();
    let timer_cd_running = countdown_running.clone();
    let timer_cd_start = countdown_start.clone();

    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            if let Some(app) = timer_app.upgrade() {
                let current_page = app.get_current_page();

                if current_page == 1 || current_page == 2 {
                    if *timer_clock_running.lock().unwrap() {
                        let now = Local::now();
                        let utc_now = Utc::now();
                        let beijing_now = now.with_timezone(&chrono_tz::Asia::Shanghai);

                        app.set_display_time(beijing_now.format("%H:%M:%S").to_string().into());
                        app.set_local_time(now.format("%Y-%m-%d %H:%M:%S").to_string().into());
                        app.set_beijing_time(
                            beijing_now.format("%Y-%m-%d %H:%M:%S").to_string().into(),
                        );
                        app.set_utc_time(utc_now.format("%Y-%m-%d %H:%M:%S").to_string().into());
                        app.set_timezone_info(get_system_timezone().into());
                        app.set_weekday_info(now.format("%A").to_string().into());
                    }
                }

                if current_page == 4 {
                    let running = *timer_sw_running.lock().unwrap();
                    let elapsed = *timer_sw_elapsed.lock().unwrap();
                    let start = *timer_sw_start.lock().unwrap();

                    let current_time = if running {
                        elapsed + start.elapsed()
                    } else {
                        elapsed
                    };

                    let total_secs = current_time.as_secs();
                    let hours = total_secs / 3600;
                    let minutes = (total_secs % 3600) / 60;
                    let seconds = total_secs % 60;
                    let millis = current_time.subsec_millis();

                    app.set_stopwatch_time(
                        format!("{:02}:{:02}:{:02}", hours, minutes, seconds).into(),
                    );
                    app.set_stopwatch_ms(format!("{:03}", millis).into());
                }

                if current_page == 5 {
                    let running = *timer_cd_running.lock().unwrap();
                    if running {
                        let total = *timer_cd_total.lock().unwrap();
                        let start = *timer_cd_start.lock().unwrap();
                        let elapsed = start.elapsed().as_secs() as u64;

                        let remaining = if total > elapsed { total - elapsed } else { 0 };

                        let mins = remaining / 60;
                        let secs = remaining % 60;

                        app.set_countdown_time(format!("{:02}:{:02}", mins, secs).into());

                        if remaining == 0 {
                            *timer_cd_running.lock().unwrap() = false;
                            app.set_countdown_running(false);
                        }
                    }
                }

                if current_page == 99 {
                    std::process::exit(0);
                }
            }
        },
    );

    app.run().unwrap();
}
