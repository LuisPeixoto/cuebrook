use tiny_skia::Pixmap;

/// Softens a drawing of one colour. Three passes of a mean look the same as the curve of a real blur.
pub fn soften(picture: &mut Pixmap, radius: f32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a shadow has few pixels")]
    let radius = radius.round().clamp(0.0, 60.0) as usize;
    if radius == 0 {
        return;
    }
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let mut points: Vec<u8> = picture.data().as_chunks::<4>().0.iter().map(|point| point[3]).collect();
    let mut line = vec![0_u8; width.max(height)];
    for _ in 0..3 {
        for row in 0..height {
            mean(&mut points, row * width, 1, width, radius, &mut line);
        }
        for column in 0..width {
            mean(&mut points, column, width, height, radius, &mut line);
        }
    }
    // It is black, so the opacity is all that there is.
    for (point, opacity) in picture.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(points) {
        *point = [0, 0, 0, opacity];
    }
}

fn mean(points: &mut [u8], start: usize, step: usize, count: usize, radius: usize, line: &mut [u8]) {
    let value = |at: usize| u32::from(points[start + at * step]);
    let mut sum: u32 = (0..radius.min(count)).map(value).sum();
    #[allow(clippy::cast_possible_truncation, reason = "a picture is much smaller than the limit")]
    let window = (radius * 2 + 1) as u32;
    for (at, out) in line[..count].iter_mut().enumerate() {
        if at + radius < count {
            sum += value(at + radius);
        }
        if at > radius {
            sum -= value(at - radius - 1);
        }
        #[allow(clippy::cast_possible_truncation, reason = "a mean of bytes is a byte")]
        {
            *out = (sum / window) as u8;
        }
    }
    for (at, out) in line[..count].iter().enumerate() {
        points[start + at * step] = *out;
    }
}
