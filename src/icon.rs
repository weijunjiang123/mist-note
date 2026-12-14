// Draw the same small check mark for the window, taskbar and installers.
pub fn pixels(n: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((n * n * 4) as usize);
    for j in 0..n {
        for i in 0..n {
            let x = (i as f32 + 0.5) / n as f32;
            let y = (j as f32 + 0.5) / n as f32;
            let edge = |d: f32| (0.5 - d * n as f32).clamp(0., 1.);
            let alpha = edge(
                ((x - 0.5).abs() - 0.27)
                    .max(0.)
                    .hypot(((y - 0.5).abs() - 0.27).max(0.))
                    - 0.20,
            );
            let line = |a: f32, b: f32, u: f32, v: f32| {
                let t = (((x - a) * u + (y - b) * v) / (u * u + v * v)).clamp(0., 1.);
                (x - a - t * u).hypot(y - b - t * v)
            };
            let white =
                edge(line(0.27, 0.51, 0.16, 0.16).min(line(0.43, 0.67, 0.30, -0.34)) - 0.055);
            for channel in [45. - 36. * y, 165. - 73. * y, 252. - 15. * y] {
                data.push((channel + (255. - channel) * white) as u8);
            }
            data.push((alpha * 255.) as u8);
        }
    }
    data
}
