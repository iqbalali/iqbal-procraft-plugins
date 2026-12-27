//! The one module that drives the app's crop, so retargeting a renamed generated method is a small
//! change (`docs/plugins/v2.md` calls the generated tier "may change with the app").
//!
//! The app's own `crop_canvas(x, y, width, height, angle, resample_to, new_width, new_height)` is
//! one step of the artwork's history: it keeps the rectangle given (canvas pixels; it may reach
//! past the edges) and makes the canvas exactly that rectangle. Growing the canvas is a rectangle
//! that reaches outside it.

use procraft_plugin::app;
use procraft_plugin::serde_json::{Value, json};

/// The generated methods this plugin drives.
/// The method as `app::method` takes it (the `app.` prefix is added there).
const CROP: &str = "canvas.crop_canvas";
/// The method as `app.api` lists it.
const LISTED: &str = "app.canvas.crop_canvas";

/// Whether the app's method list has them as this plugin drives them: `app.api`'s answer.
pub fn listed(api: &Value) -> bool {
    api.get("methods")
        .and_then(Value::as_array)
        .is_some_and(|methods| methods.iter().any(|m| m.get("name").and_then(Value::as_str) == Some(LISTED)))
}

/// Crops to `frame` (`[left, top, width, height]`, canvas pixels, unturned, unresampled): the
/// canvas becomes exactly the frame, whatever it held beyond the old canvas new. An error if the
/// app refused (no canvas shown yet, or the GPU couldn't make the new canvas).
pub fn crop_to(frame: [i64; 4]) -> Result<(), String> {
    let reply = app::method(
        CROP,
        &json!({
            "x": frame[0] as f64,
            "y": frame[1] as f64,
            "width": frame[2] as f64,
            "height": frame[3] as f64,
            "angle": 0.0,
            "resample_to": false,
            "new_width": 0,
            "new_height": 0,
        }),
    )
    .map_err(|e| e.to_string())?;
    if reply.as_bool().unwrap_or(false) {
        Ok(())
    } else {
        Err("the canvas couldn't be grown".to_owned())
    }
}
