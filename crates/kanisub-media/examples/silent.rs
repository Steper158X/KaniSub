//! Plays to the real device at no volume and measures by the clock and the
//! samples it took: `silent <file>`. Nothing can be heard.
use std::sync::Arc;
use std::time::{Duration, Instant};

use kanisub_media::{Output, Player, Sound};

fn main() {
    env_logger::init();
    let path = std::env::args().nth(1).unwrap();
    let sound = Arc::new(Sound::open(path.as_ref(), None).unwrap());
    let rate = i64::from(sound.rate());
    let player = Player::new(sound.clone(), Output::Silent);
    std::thread::sleep(Duration::from_millis(500));
    let ms = |t: Duration| t.as_secs_f64() * 1000.0;
    let (mut given, mut heard, mut ends) = (vec![], vec![], vec![]);
    for i in 0..20 {
        // Now and then after a rest, when the device has been let go.
        if i % 10 == 9 {
            std::thread::sleep(Duration::from_millis(3000));
        }
        let from = sound.length() * (i * 7 % 20) / 20;
        let start = Instant::now();
        player.play(from, from + rate / 2);
        while player.position().is_some() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let took = start.elapsed();
        let Some(started) = player.start() else { panic!("{:?}", player.trouble()) };
        given.push(ms(started.given));
        heard.push(ms(started.heard));
        ends.push(ms(took) - ms(started.heard) - 500.0);
        std::thread::sleep(Duration::from_millis(100));
    }
    for (name, all) in
        [("first sample given", &mut given), ("first sample heard", &mut heard), ("end beside the clock", &mut ends)]
    {
        all.sort_by(f64::total_cmp);
        println!("{name}: median {:.1} ms, {:.1} to {:.1}", all[10], all[0], all[19]);
    }
    // Whether the clock of the device runs with that of the computer.
    player.play(0, rate * 20);
    std::thread::sleep(Duration::from_millis(300));
    let (first, at) = (player.position().unwrap(), Instant::now());
    std::thread::sleep(Duration::from_secs(10));
    let went = (player.position().unwrap() - first) as f64 / rate as f64;
    println!("after ten seconds the clock is {:.2} ms off", (went - at.elapsed().as_secs_f64()) * 1000.0);
    println!("samples given and late: {:?}", player.counted());
}
