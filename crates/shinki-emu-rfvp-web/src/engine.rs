// SPDX-License-Identifier: MPL-2.0
use super::{audio::Audio, files::Files, RUN};
use rfvp::{host_api::*, RfvpBootConfig, RfvpCore};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_name = rfvpPresent)]
    fn present(data: &[u8], width: u32, height: u32) -> Result<(), JsValue>;
}
struct Clock(u64);
impl RfvpClock for Clock {
    fn ticks_us(&mut self) -> u64 {
        self.0
    }
    fn wall_time(&mut self) -> Option<WallTime> {
        let d = js_sys::Date::new_0();
        Some(WallTime {
            year: d.get_full_year() as u16,
            month: (d.get_month() + 1) as u8,
            day: d.get_date() as u8,
            day_of_week: d.get_day() as u8,
            hour: d.get_hours() as u8,
            minute: d.get_minutes() as u8,
        })
    }
}
struct Host {
    files: Files,
    raster: SoftRaster,
    pcm: Audio,
    clock: Clock,
}
impl RfvpHost for Host {
    type FileSystem = Files;
    type Renderer = SoftRaster;
    type Audio = Audio;
    type Clock = Clock;
    fn fs(&mut self) -> &mut Files {
        &mut self.files
    }
    fn renderer(&mut self) -> &mut SoftRaster {
        &mut self.raster
    }
    fn audio(&mut self) -> &mut Audio {
        &mut self.pcm
    }
    fn clock(&mut self) -> &mut Clock {
        &mut self.clock
    }
}
fn error(e: RfvpError) -> JsValue {
    JsValue::from_str(&format!("RFVP: {e}"))
}
pub struct WebEngine {
    vm: Box<RfvpCore>,
    host: Host,
    last: Option<f64>,
    closed: bool,
}
impl WebEngine {
    pub fn new(w: u32, h: u32) -> Result<Self, JsValue> {
        let mut host = Host {
            files: Files,
            raster: SoftRaster::new(w, h),
            pcm: Audio::new(),
            clock: Clock(0),
        };
        let mut vm = Box::new(RfvpCore::new(Default::default()));
        if let Err(e) = vm.boot(&mut host, RfvpBootConfig::default()) {
            return Err(JsValue::from_str(&format!(
                "RFVP boot: {e} {:?}",
                vm.last_error_detail()
            )));
        }
        Ok(Self {
            vm,
            host,
            last: None,
            closed: false,
        })
    }
    pub fn step(&mut self, now: f64) -> Result<(), JsValue> {
        let delta = self
            .last
            .replace(now)
            .map_or(16667, |last| ((now - last).clamp(1., 100.) * 1000.) as u64);
        self.host.clock.0 += delta;
        self.vm.tick(&mut self.host).map_err(error)?;
        let (w, h) = self.host.raster.output_size();
        present(bytemuck::cast_slice(self.host.raster.frame()), w, h)?;
        self.closed = self.vm.quit_requested();
        Ok(())
    }
    pub fn resize(&mut self, w: u32, h: u32) -> Result<(), JsValue> {
        self.host.raster.resize_output(w, h).map_err(error)
    }
    pub fn input(
        &mut self,
        kind: u32,
        x: f32,
        y: f32,
        code: i32,
        value: f32,
    ) -> Result<(), JsValue> {
        let (x, y) = self.host.raster.output_to_virtual(x, y);
        let (x, y) = (x as i32, y as i32);
        let button = match code {
            1 => PointerButton::Left,
            2 => PointerButton::Right,
            _ => PointerButton::Middle,
        };
        let key = match code {
            13 => KeyCode::Return,
            27 => KeyCode::Escape,
            32 => KeyCode::Space,
            9 => KeyCode::Tab,
            16 => KeyCode::Shift,
            17 => KeyCode::Control,
            37 => KeyCode::Left,
            38 => KeyCode::Up,
            39 => KeyCode::Right,
            40 => KeyCode::Down,
            48..=57 | 65..=90 => KeyCode::Character(code as u8 as char),
            _ => KeyCode::Unknown(code as u32),
        };
        let modifiers = InputModifiers::empty();
        self.vm
            .push_event(match kind {
                1 => RfvpEvent::PointerMove {
                    x,
                    y,
                    in_screen: true,
                },
                2 => RfvpEvent::PointerDown { x, y, button },
                3 => RfvpEvent::PointerUp { x, y, button },
                4 => RfvpEvent::KeyDown {
                    key,
                    repeat: false,
                    modifiers,
                },
                5 => RfvpEvent::KeyUp { key, modifiers },
                6 => RfvpEvent::Wheel {
                    delta_x: 0,
                    delta_y: value as i32,
                },
                7 => RfvpEvent::PointerMove {
                    x,
                    y,
                    in_screen: false,
                },
                _ => return Err("unsupported input".into()),
            })
            .map_err(error)
    }
    pub fn pause(&mut self, mask: u32) -> Result<(), JsValue> {
        self.last = None;
        self.vm
            .push_event(if mask == 0 {
                RfvpEvent::FocusGained
            } else {
                RfvpEvent::FocusLost
            })
            .map_err(error)
    }
    pub fn request_close(&mut self) -> Result<(), JsValue> {
        self.vm.push_event(RfvpEvent::Quit).map_err(error)?;
        self.vm.tick(&mut self.host).map_err(error)?;
        self.closed = true;
        Ok(())
    }
    pub fn take_closed(&mut self) -> bool {
        std::mem::take(&mut self.closed)
    }
}
#[wasm_bindgen(js_name=renderAudio)]
pub fn render_audio(out: &mut [f32]) -> Result<(), JsValue> {
    out.fill(0.);
    if out.len() > 32768 || out.len() % 2 != 0 {
        return Err("invalid audio request".into());
    }
    RUN.with_borrow_mut(|slot| {
        if let Some(run) = slot
            .as_mut()
            .filter(|r| r.status == shinki_emu_abi::SESSION_RUNNING)
        {
            run.engine.host.pcm.pull(out).map_err(error)?;
        }
        Ok(())
    })
}
