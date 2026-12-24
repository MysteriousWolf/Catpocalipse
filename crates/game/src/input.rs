//! Keyboard and mouse, gamepad, and thumbs, all boiled down to the same [`PlayerInput`] plus camera moves.

use crate::client::{Client, Stage};
use crate::hud::wheel::{SLOTS, Say, pick};
use crate::settings::Settings;
use crate::ui::{Act, Nav, Pointers, Pressed, Thumb};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use catsim::world::{Order, PlayerInput};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Keys,
    Pad,
    Touch,
}

#[derive(Resource, Default)]
pub struct Controls {
    /// Steering is relative to the camera until [`Controls::world`] turns it.
    pub input: PlayerInput,
    /// Radians the view turns this frame.
    pub look: Vec2,
    pub zoom: f32,
    /// Seconds since the player last turned the view.
    pub idle: f32,
    pub device: Device,
    /// Left thumb: where it went down and where it is, logical pixels.
    pub stick: Option<(Vec2, Vec2)>,
    pub flip_view: bool,
    /// The wheel is open, and this is where the player points. 1 is a full push.
    pub wheel: Option<Vec2>,
    /// Seconds its key has been down.
    wheel_held: f32,
    /// On the big map: screens to move and doublings to grow, this frame.
    pub pan: Vec2,
    pub grow: f32,
    /// Put the pin in the middle of the big map.
    pub pin: bool,
}

/// Thumb travel for a full run, and beyond it a sprint. Logical pixels.
pub const STICK: f32 = 52.0;
const DEAD: f32 = 0.16;
/// Seconds until a held key opens the wheel.
const OPENS: f32 = 0.2;

impl Controls {
    /// The input with steering turned into world directions.
    pub fn world(&self, yaw: f32) -> PlayerInput {
        let mut input = self.input;
        let (right, ahead) = (input.steer.x as f32, input.steer.z as f32);
        let flat = Vec2::new(right, ahead).clamp_length_max(1.0);
        let (s, c) = yaw.sin_cos();
        input.steer.x = f64::from(s * flat.y - c * flat.x);
        input.steer.z = f64::from(c * flat.y + s * flat.x);
        input
    }
}

fn past_dead(v: Vec2) -> Vec2 {
    let l = v.length();
    if l < DEAD {
        Vec2::ZERO
    } else {
        v / l * ((l - DEAD) / (1.0 - DEAD)).min(1.0)
    }
}

/// Mouse travel in pixels, without the leaps some browsers report while the mouse is caught.
fn hand(moved: Vec2, dt: f32) -> Vec2 {
    let fastest = 150.0 + 9000.0 * dt;
    if moved.length() > fastest { Vec2::ZERO } else { moved.clamp_length_max(400.0) }
}

#[allow(clippy::too_many_arguments)]
pub fn gather(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    pointers: Res<Pointers>,
    settings: Res<Settings>,
    client: Res<Client>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    windows: Query<&Window>,
    mut nav: ResMut<Nav>,
    mut out: ResMut<Controls>,
    mut held: Local<(u32, f32)>,
    mut say: MessageWriter<Pressed>,
) {
    use KeyCode::*;
    let tapped = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let down = |k: &[KeyCode]| k.iter().any(|k| keys.pressed(*k));
    let pad_tap = |b| pads.iter().any(|p| p.just_pressed(b));
    let pad_down = |b| pads.iter().any(|p| p.pressed(b));
    let playing = client.stage == Stage::Play;
    out.idle += time.delta_secs().min(0.1);
    out.look = Vec2::ZERO;
    out.zoom = 0.0;
    out.input = PlayerInput::default();
    out.flip_view = false;

    if keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some() {
        out.device = Device::Keys;
    }
    if pads.iter().any(|p| p.get_just_pressed().next().is_some() || p.left_stick().length() > 0.4) {
        out.device = Device::Pad;
    }
    if pointers.all.iter().any(|p| p.pressed && p.id != crate::ui::MOUSE) {
        out.device = Device::Touch;
    }

    let back = tapped(&[Escape]) || pad_tap(GamepadButton::East);
    if !playing {
        out.stick = None;
        nav.down += i32::from((tapped(&[ArrowDown]) || (client.stage != Stage::Map && tapped(&[Tab]))) || pad_tap(GamepadButton::DPadDown))
            - i32::from(tapped(&[ArrowUp]) || pad_tap(GamepadButton::DPadUp));
        nav.right += i32::from(tapped(&[ArrowRight]) || pad_tap(GamepadButton::DPadRight))
            - i32::from(tapped(&[ArrowLeft]) || pad_tap(GamepadButton::DPadLeft));
        nav.ok |= tapped(&[Enter, NumpadEnter]) || pad_tap(GamepadButton::South);
        out.wheel = None;
        out.wheel_held = 0.0;
        let typing = client.typing.is_some();
        let close = client.stage == Stage::Map && !typing && tapped(&[Tab, KeyM]);
        if !typing {
            let turn = i32::from(tapped(&[KeyE]) || pad_tap(GamepadButton::RightTrigger)) - i32::from(tapped(&[KeyQ]) || pad_tap(GamepadButton::LeftTrigger));
            if turn != 0 {
                say.write(Pressed(Act::Turn(turn)));
            }
        }
        let dt = time.delta_secs().min(0.1);
        let both = |plus: &[KeyCode], minus: &[KeyCode]| f32::from(u8::from(down(plus))) - f32::from(u8::from(down(minus)));
        let stick: Vec2 = pads.iter().map(|p| past_dead(p.left_stick())).sum();
        out.pan = Vec2::new(both(&[KeyD], &[KeyA]) + stick.x, both(&[KeyS], &[KeyW]) - stick.y) * dt * 0.9;
        let pull = |b| f32::from(u8::from(pad_down(b)));
        let notch = if wheel.unit == MouseScrollUnit::Line { 0.35 } else { 0.004 };
        out.grow = (both(&[Equal, NumpadAdd], &[Minus, NumpadSubtract]) + pull(GamepadButton::RightTrigger2) - pull(GamepadButton::LeftTrigger2)) * dt * 1.8 + wheel.delta.y * notch;
        out.pin = nav.ok && client.stage == Stage::Map;
        // The cat on the turntable turns with whatever drags beside the list.
        if matches!(client.stage, Stage::Create(_)) {
            let drag: f32 = pointers.all.iter().filter(|p| !pointers.taken.contains(&p.id)).map(|p| p.moved.x).sum();
            let push: f32 = pads.iter().map(|p| past_dead(p.right_stick()).x).sum();
            out.look.x = drag * 0.009 + push * dt * 3.0;
            if out.look.x != 0.0 {
                out.idle = 0.0;
            }
        }
        if back || pad_tap(GamepadButton::Start) || close {
            say.write(Pressed(Act::Back));
            nav.down = 0;
        }
        return;
    }

    if tapped(&[Escape, KeyP]) || pad_tap(GamepadButton::Start) {
        say.write(Pressed(Act::Pause));
    }
    if tapped(&[Tab, KeyM]) || pad_tap(GamepadButton::Select) {
        say.write(Pressed(Act::Map));
    }
    let orders = [
        (Digit1, GamepadButton::DPadUp, Order::Follow),
        (Digit2, GamepadButton::DPadDown, Order::Hold),
        (Digit3, GamepadButton::DPadRight, Order::Attack),
    ];
    for (key, button, order) in orders {
        if tapped(&[key]) || pad_tap(button) {
            say.write(Pressed(Act::Order(order)));
        }
    }

    // Nobody needs to meow on a gamepad as badly as they need the other cat.
    let paired = client.partner().is_some();
    let swap = tapped(&[KeyX]) || (paired && pad_tap(GamepadButton::DPadLeft)) || (pointers.held.contains(&Thumb::Swap) && !client.thumbs_before.contains(&Thumb::Swap));
    if swap && paired {
        say.write(Pressed(Act::Swap));
    }

    // Steering.
    let axis = |plus: &[KeyCode], minus: &[KeyCode]| f32::from(u8::from(down(plus))) - f32::from(u8::from(down(minus)));
    let mut steer = Vec2::new(axis(&[KeyD, ArrowRight], &[KeyA, ArrowLeft]), axis(&[KeyW, ArrowUp], &[KeyS, ArrowDown]));
    let mut look = Vec2::ZERO;
    for p in &pads {
        steer += past_dead(p.left_stick());
        let v = past_dead(p.right_stick());
        // Slow near the middle for aiming, quick at the rim.
        look += v * v.length() * Vec2::new(3.4, -2.4) * time.delta_secs();
    }
    let locked = cursor.iter().any(|c| c.grab_mode != CursorGrabMode::None);
    // Taking hold of the mouse makes it jump, a few frames later when the browser gets round to it. A slow
    // computer spends more than the wait on one frame, so frames count as well as seconds.
    let dt = time.delta_secs();
    *held = if locked && browser_holds() { (held.0 + 1, held.1 + dt.min(0.05)) } else { (0, 0.0) };
    if held.0 > 3 && held.1 > 0.15 || mouse.pressed(MouseButton::Middle) {
        look += hand(motion.delta, dt) * Vec2::new(0.0024, 0.0021);
    }

    // Thumbs: the left one walks, the right one looks.
    let half = windows.iter().next().map_or(480.0, Window::width) * 0.42;
    let mut stick = None;
    let mut sprint = false;
    for p in pointers.all.iter().filter(|p| p.id != crate::ui::MOUSE && !p.released) {
        if pointers.taken.contains(&p.id) {
            // A thumb resting on a button may still turn the view.
            look += p.moved * 0.0045;
        } else if p.start.x < half {
            let v = (p.at - p.start) / STICK;
            steer += Vec2::new(v.x, -v.y).clamp_length_max(1.0);
            sprint |= v.length() > 1.35;
            stick = Some((p.start, p.at));
        } else {
            look += p.moved * 0.0065;
        }
    }
    out.stick = stick;

    // A tap says the usual thing. Held, the wheel opens, and the hand that looks points instead.
    let talk = down(&[KeyV]) || pad_down(GamepadButton::LeftTrigger) || pointers.held.contains(&Thumb::Meow);
    let mut said = None;
    let mut tap = false;
    if talk {
        out.wheel_held += dt;
        if out.wheel_held > OPENS {
            let mut aim = out.wheel.unwrap_or(Vec2::ZERO);
            aim = (aim + motion.delta * 0.012).clamp_length_max(1.0);
            for p in &pads {
                let push = past_dead(p.right_stick()) + past_dead(p.left_stick());
                if push.length() > 0.2 {
                    aim = Vec2::new(push.x, -push.y).clamp_length_max(1.0);
                }
            }
            if out.device == Device::Touch {
                aim = pointers.all.iter().filter(|p| pointers.taken.contains(&p.id)).map(|p| (p.at - p.start) / 60.0).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(aim);
            }
            out.wheel = Some(aim);
            look = Vec2::ZERO;
        }
    } else {
        tap = out.wheel_held > 0.0 && out.wheel.is_none();
        said = out.wheel.take().and_then(pick).map(|i| SLOTS[i].0);
        out.wheel_held = 0.0;
    }
    if let Some(Say::Order(order)) = said {
        say.write(Pressed(Act::Order(order)));
    }
    if out.wheel.is_some() && out.device == Device::Pad {
        steer = Vec2::ZERO;
    }
    let pad_talks = out.device == Device::Pad;

    let held = |t| pointers.held.contains(&t);
    let new = |t| held(t) && !client.thumbs_before.contains(&t);
    let i = &mut out.input;
    i.steer.x = f64::from(steer.x);
    i.steer.z = f64::from(steer.y);
    i.steer.sprint = sprint || down(&[ShiftLeft, ShiftRight]) || pad_down(GamepadButton::RightTrigger2) || pad_down(GamepadButton::LeftThumb);
    i.steer.crouch = down(&[KeyC, ControlLeft]) || mouse.pressed(MouseButton::Right) || pad_down(GamepadButton::LeftTrigger2) || held(Thumb::Stalk);
    i.steer.jump = down(&[Space]) || pad_down(GamepadButton::South) || held(Thumb::Leap);
    i.interact = down(&[KeyE]) || pad_down(GamepadButton::North) || held(Thumb::Use);
    i.attack = (locked && mouse.just_pressed(MouseButton::Left)) || tapped(&[KeyJ]) || pad_tap(GamepadButton::West) || new(Thumb::Swipe);
    i.hiss = tapped(&[KeyQ]) || (tap && pad_talks) || said == Some(Say::Hiss);
    i.blink = tapped(&[KeyF]) || pad_tap(GamepadButton::East) || said == Some(Say::Blink);
    i.meow = (tap && !pad_talks) || (!paired && pad_tap(GamepadButton::DPadLeft)) || said == Some(Say::Meow);
    i.groom = tapped(&[KeyG]) || pad_tap(GamepadButton::Mode) || new(Thumb::Wash);
    i.ability = tapped(&[KeyR]) || pad_tap(GamepadButton::RightTrigger) || new(Thumb::Ability);
    out.flip_view = tapped(&[KeyT]) || pad_tap(GamepadButton::RightThumb);

    let speed = settings.look_speed as f32 / 100.0;
    if settings.flip_look {
        look.y = -look.y;
    }
    if look != Vec2::ZERO {
        out.idle = 0.0;
    }
    out.look = look * speed;
    let step = if wheel.unit == MouseScrollUnit::Line { 0.12 } else { 0.0015 };
    out.zoom = -wheel.delta.y * step;
}

/// Whether the browser really holds the mouse. It takes its time, may refuse, and lets go at Escape
/// without telling the page about the key.
#[cfg(target_arch = "wasm32")]
fn browser_holds() -> bool {
    web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.pointer_lock_element().is_some())
}
#[cfg(not(target_arch = "wasm32"))]
fn browser_holds() -> bool {
    true
}

/// Catches the mouse while playing, on a click. Losing it, as Escape does in a browser, pauses.
pub fn mouse_lock(
    time: Res<Time<Real>>,
    // Seconds spent waiting for the browser; none once it holds.
    mut waiting: Local<Option<f32>>,
    client: Res<Client>,
    pointers: Res<Pointers>,
    controls: Res<Controls>,
    mut cursor: Query<(&mut CursorOptions, &Window), With<PrimaryWindow>>,
    mut had: Local<bool>,
    mut say: MessageWriter<Pressed>,
) {
    let Ok((mut cursor, window)) = cursor.single_mut() else {
        return;
    };
    let playing = client.stage == Stage::Play;
    let locked = cursor.grab_mode != CursorGrabMode::None;
    if !playing || !window.focused {
        if locked {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        if playing && *had {
            say.write(Pressed(Act::Pause));
        }
        *had = false;
        return;
    }
    if locked {
        match &mut *waiting {
            _ if browser_holds() => *waiting = None,
            Some(t) if *t < 1.0 => *t += time.delta_secs(),
            // Refused: free the mouse, and the next click asks again.
            Some(_) => {
                cursor.grab_mode = CursorGrabMode::None;
                cursor.visible = true;
                *had = false;
            }
            None => {
                cursor.grab_mode = CursorGrabMode::None;
                cursor.visible = true;
                *had = false;
                say.write(Pressed(Act::Pause));
            }
        }
        return;
    }
    let clicked = pointers.all.iter().any(|p| p.id == crate::ui::MOUSE && p.pressed);
    let just_started = client.stage_age < 0.1 && controls.device == Device::Keys;
    if !locked && !pointers.touch && (clicked || just_started) {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        *waiting = Some(0.0);
        *had = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leap_of_the_caught_mouse_does_not_turn_the_view() {
        assert_eq!(hand(Vec2::new(-300.0, -400.0), 1.0 / 60.0), Vec2::ZERO);
        let flick = Vec2::new(90.0, 20.0);
        assert_eq!(hand(flick, 1.0 / 60.0), flick);
        // A slow frame holds more of the same movement.
        let slow = Vec2::new(380.0, 0.0);
        assert_eq!(hand(slow, 0.1), slow);
    }
}
