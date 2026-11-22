//! Bounded, request-scoped observations; no recorder, timers or persistent frames.
use serde_json::{json, Value};
use std::future::Future;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const FRAME_NOTE: &str = "Frames are ordered oldest to newest, with timestamps in the tool receipt. Analyze the game/genre and confidence, mode, readable HUD, objective and visible changes; distinguish observed facts, inferences and unknowns. Do not invent controls or hidden state. Give a useful next step for the user's question. A single frame cannot establish motion.";

pub fn options(args: &Value) -> Result<(usize, u64), String> {
    let frames = args.get("frames").map(|v| v.as_u64().ok_or("frames must be an integer from 1 to 3")).transpose()?.unwrap_or(2);
    let interval = args.get("intervalMs").map(|v| v.as_u64().ok_or("intervalMs must be an integer from 250 to 1500")).transpose()?.unwrap_or(600);
    if !(1..=3).contains(&frames) || !(250..=1500).contains(&interval) {
        return Err("Use 1–3 frames and intervalMs between 250 and 1500.".into());
    }
    Ok((frames as usize, interval))
}

pub async fn observe<F, Fut>(args: &Value, mut capture: F) -> Result<(Value, Vec<String>), String>
where F: FnMut() -> Fut, Fut: Future<Output = Result<(String, Value), String>> {
    let (count, interval) = options(args)?;
    let started = Instant::now();
    let mut frames = Vec::new();
    let mut images = Vec::new();
    let mut previous: Option<Value> = None;
    for index in 0..count {
        if index > 0 { tokio::time::sleep(Duration::from_millis(interval)).await; }
        let (image, foreground) = capture().await?;
        if !image.starts_with("data:image/") { return Err("Screen capture returned no usable image.".into()); }
        if let Some(before) = &previous {
            if before != &foreground { return Err("Foreground window changed during observation. No sequence attached; focus the game and try again.".into()); }
        }
        previous = Some(foreground.clone());
        frames.push(json!({"frame":index + 1, "elapsedMs":started.elapsed().as_millis() as u64,
            "timestampMs":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
            "foreground":foreground}));
        images.push(image);
    }
    let hints=crate::game_knowledge::hints(previous.as_ref().unwrap_or(&Value::Null));
    Ok((json!({"frames":frames,"note":FRAME_NOTE,"continuousRecording":false,"knowledgeHints":hints}), images))
}

pub fn image_message(images: &[String], note: &str) -> Value {
    let mut parts = vec![json!({"type":"text","text":format!("{}\nImages are ordered oldest to newest. See the tool receipts for timestamps and context.",note)})];
    parts.extend(images.iter().take(3).enumerate().flat_map(|(i,url)| [
        json!({"type":"text","text":format!("Frame {}",i+1)}),
        json!({"type":"image_url","image_url":{"url":url}})]));
    json!({"role":"user","content":parts})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_bounds() {
        assert_eq!(options(&json!({})).unwrap(), (2,600));
        for args in [json!({"frames":0}),json!({"frames":4}),json!({"frames":1.2}),json!({"frames":"2"}),json!({"intervalMs":249}),json!({"intervalMs":1501}),json!({"intervalMs":null})] {
            assert!(options(&args).is_err(), "{}",args);
        }
    }
    #[tokio::test]
    async fn ordered_frames_and_atomic_failures() {
        let mut n = 0;
        let (receipt,images) = observe(&json!({"frames":2,"intervalMs":250}),|| {
            n+=1; let i=n; async move {Ok((format!("data:image/png;base64,frame{}",i),json!({"title":"Game","process":"game.exe"})))}
        }).await.unwrap();
        assert_eq!(images.len(),2);
        assert_eq!(receipt["frames"][1]["frame"],2);
        assert!(receipt["frames"][1]["elapsedMs"].as_u64().unwrap() >= 250);
        let message = image_message(&images,"Receipt above");
        assert_eq!(message["content"][4]["image_url"]["url"], images[1]);
        let mut n=0;
        assert!(observe(&json!({"frames":2,"intervalMs":250}),|| {
            n+=1; let i=n; async move { Ok(("data:image/png;base64,test".into(),json!({"title":i}))) }
        }).await.unwrap_err().contains("changed"));
        assert!(observe(&json!({"frames":1}),|| async { Err("capture failed".into()) }).await.is_err());
    }
}
