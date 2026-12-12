//! A test effect that keeps a block of memory every frame and never frees it. Shimmer RGB restarts
//! an effect that fills most of its memory, so this one starts over every few seconds. The
//! canvas shows how full it is: a bar filling from the left, amber turning red, with a white
//! flash after each restart.

const WIDTH: usize = 320;
const HEIGHT: usize = 200;
/// Memory an effect may use (`docs/effects-sdk.md`), and the share at which it is restarted.
const LIMIT: f32 = 16.0 * 1024.0 * 1024.0 * 0.75;

// all zeros, so it takes no room in the module file
static mut PIXELS: [u8; WIDTH * HEIGHT * 3] = [0; WIDTH * HEIGHT * 3];
static mut KEPT_EACH: usize = 32 * 1024;
static mut KEPT: usize = 0;
static mut FRAMES: u32 = 0;

fn buffer() -> &'static mut [u8; WIDTH * HEIGHT * 3] {
    unsafe { &mut *&raw mut PIXELS }
}

#[unsafe(no_mangle)]
pub extern "C" fn pixels() -> i32 {
    buffer().as_ptr() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn set(index: i32, value: f32) {
    if index == 0 {
        unsafe { KEPT_EACH = value.clamp(1.0, 256.0) as usize * 1024 };
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn frame(_t: f32) {
    // filled with ones so the memory is really used, then forgotten on purpose
    let block = vec![1u8; unsafe { KEPT_EACH }];
    std::mem::forget(block);
    let (kept, frames) = unsafe {
        KEPT += KEPT_EACH;
        FRAMES += 1;
        (KEPT, FRAMES)
    };
    let full = (kept as f32 / LIMIT).min(1.0);
    let fill = (full * WIDTH as f32) as usize;
    // a fresh start shows as a white flash fading over the first half second
    let flash = (1.0 - frames as f32 / 15.0).max(0.0);
    let bar = [255.0, 190.0 * (1.0 - full), 0.0];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let base = if x < fill { bar } else { [12.0, 8.0, 20.0] };
            let at = (y * WIDTH + x) * 3;
            for c in 0..3 {
                buffer()[at + c] = (base[c] + (255.0 - base[c]) * flash) as u8;
            }
        }
    }
}
