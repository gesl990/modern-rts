//! 只读消费 `shared` 事件并生成屏幕空间特效：
//! 雷达探测扩散环、爆炸冲击环 + 粒子、拦截弹道曳光与命中闪光、电子干扰脉冲。
//!
//! 所有动画与生命周期使用 `Time::elapsed_secs()`（f32）计算，仅用于显示，
//! 不会回写任何模拟 / 战斗数值；也不使用随机数库，粒子方向由整数哈希确定。

use bevy::prelude::*;

use crate::render::theme;
use crate::shared::{
    ExplosionEvent, InterceptionEvent, JammingActiveEvent, RadarDetectedEvent, TeamId,
};

const DETECTION_DURATION: f32 = 0.90;
const EXPLOSION_DURATION: f32 = 0.60;
const JAMMING_BURST_DURATION: f32 = 0.45;

/// 拦截弹从 origin 飞到 target 的时间，以及到达后命中闪光的持续时间。
const TRACER_TRAVEL_TIME: f32 = 0.14;
const FLASH_TIME: f32 = 0.32;
const INTERCEPT_SUCCESS_DURATION: f32 = TRACER_TRAVEL_TIME + FLASH_TIME;
const INTERCEPT_MISS_DURATION: f32 = 0.26;

/// 雷达发现目标：目标位置扩散的青色探测环。
#[derive(Clone, Copy)]
pub struct DetectionPulse {
    pub pos: Vec2,
    pub started: f32,
    pub duration: f32,
    pub start_radius: f32,
    pub end_radius: f32,
}

/// 爆炸：橙黄冲击环 + 放射粒子，约 0.6s。
#[derive(Clone, Copy)]
pub struct ExplosionFx {
    pub pos: Vec2,
    pub radius: f32,
    pub started: f32,
    pub seed: u32,
}

/// 防空拦截：origin→target 的发光弹道曳光；成功时目标处闪光。
#[derive(Clone, Copy)]
pub struct InterceptorFx {
    pub origin: Vec2,
    pub target: Vec2,
    pub team: TeamId,
    pub successful: bool,
    pub started: f32,
    pub duration: f32,
}

/// 电子干扰生效时的紫色扩散脉冲。
#[derive(Clone, Copy)]
pub struct JammingBurst {
    pub pos: Vec2,
    pub radius: f32,
    pub started: f32,
}

/// 当前活跃的特效列表（局部渲染资源，仅渲染层读写）。
#[derive(Resource, Default)]
pub struct VisualEffects {
    pub detection_pulses: Vec<DetectionPulse>,
    pub explosions: Vec<ExplosionFx>,
    pub interceptors: Vec<InterceptorFx>,
    pub jamming_bursts: Vec<JammingBurst>,
    seed_counter: u32,
}

impl VisualEffects {
    fn prune(&mut self, now: f32) {
        self.detection_pulses
            .retain(|fx| now - fx.started <= fx.duration);
        self.explosions
            .retain(|fx| now - fx.started <= EXPLOSION_DURATION);
        self.interceptors
            .retain(|fx| now - fx.started <= fx.duration);
        self.jamming_bursts
            .retain(|fx| now - fx.started <= JAMMING_BURST_DURATION);
    }
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^ (x >> 16)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// 每帧读取事件队列，把新事件转成特效记录，并清理过期特效。
///
/// 战斗层可能每个固定 tick 都重复发出同类事件（例如持续探测 / 持续干扰），
/// 因此对同一位置短时间内的重复事件做去重，避免特效叠加爆炸。
pub fn collect_visual_events(
    time: Res<Time>,
    mut radar_events: EventReader<RadarDetectedEvent>,
    mut explosion_events: EventReader<ExplosionEvent>,
    mut interception_events: EventReader<InterceptionEvent>,
    mut jam_events: EventReader<JammingActiveEvent>,
    mut effects: ResMut<VisualEffects>,
) {
    let now = time.elapsed_secs();
    effects.prune(now);

    for event in radar_events.read() {
        let pos = theme::render_position(event.position);
        let duplicate = effects
            .detection_pulses
            .iter()
            .any(|fx| now - fx.started < 0.45 && fx.pos.distance_squared(pos) < 1.0);
        if duplicate {
            continue;
        }
        effects.detection_pulses.push(DetectionPulse {
            pos,
            started: now,
            duration: DETECTION_DURATION,
            start_radius: 0.35,
            end_radius: 3.4,
        });
    }

    for event in explosion_events.read() {
        let radius = event.radius.to_num::<f32>().clamp(0.9, 6.0);
        effects.seed_counter = effects.seed_counter.wrapping_add(1);
        let seed = hash_u32(effects.seed_counter);
        effects.explosions.push(ExplosionFx {
            pos: theme::render_position(event.position),
            radius,
            started: now,
            seed,
        });
    }

    for event in interception_events.read() {
        let origin = theme::render_position(event.origin);
        let target = theme::render_position(event.target);
        let duplicate = effects.interceptors.iter().any(|fx| {
            now - fx.started < 0.06
                && fx.origin.distance_squared(origin) < 0.3
                && fx.target.distance_squared(target) < 0.3
        });
        if duplicate {
            continue;
        }
        effects.interceptors.push(InterceptorFx {
            origin,
            target,
            team: event.team,
            successful: event.successful,
            started: now,
            duration: if event.successful {
                INTERCEPT_SUCCESS_DURATION
            } else {
                INTERCEPT_MISS_DURATION
            },
        });
    }

    for event in jam_events.read() {
        let pos = theme::render_position(event.center);
        let duplicate = effects
            .jamming_bursts
            .iter()
            .any(|fx| now - fx.started < 0.30 && fx.pos.distance_squared(pos) < 1.0);
        if duplicate {
            continue;
        }
        effects.jamming_bursts.push(JammingBurst {
            pos,
            radius: event.radius.to_num::<f32>().clamp(1.0, 18.0),
            started: now,
        });
    }
}

/// 每帧以 Gizmos 绘制全部活跃特效。
pub fn draw_effects(time: Res<Time>, effects: Res<VisualEffects>, mut gizmos: Gizmos) {
    let now = time.elapsed_secs();
    draw_detection_pulses(&mut gizmos, &effects, now);
    draw_explosions(&mut gizmos, &effects, now);
    draw_interceptors(&mut gizmos, &effects, now);
    draw_jamming_bursts(&mut gizmos, &effects, now);
}

fn draw_detection_pulses(gizmos: &mut Gizmos, effects: &VisualEffects, now: f32) {
    for fx in &effects.detection_pulses {
        let t = (now - fx.started) / fx.duration;
        if !(0.0..=1.0).contains(&t) {
            continue;
        }
        let ease = ease_out(t);
        let fade = 1.0 - t;
        let iso = Isometry2d::from_translation(fx.pos);
        let radius = fx.start_radius + (fx.end_radius - fx.start_radius) * ease;
        gizmos
            .circle_2d(iso, radius, theme::cyan_alpha(0.85 * fade))
            .resolution(theme::ring_resolution(radius));
        let inner = fx.start_radius + (fx.end_radius - fx.start_radius) * ease * 0.62;
        gizmos
            .circle_2d(iso, inner, theme::cyan_alpha(0.38 * fade))
            .resolution(theme::ring_resolution(inner));

        // 四个方向的刻度线，强调「探测锁定」
        for k in 0..4 {
            let angle = k as f32 * std::f32::consts::FRAC_PI_2;
            let dir = Vec2::new(angle.cos(), angle.sin());
            gizmos.line_2d(
                fx.pos + dir * (radius - 0.22),
                fx.pos + dir * (radius + 0.22),
                theme::cyan_alpha(0.8 * fade),
            );
        }
        gizmos
            .circle_2d(iso, 0.10 + 0.10 * fade, theme::cyan_alpha(0.9 * fade))
            .resolution(12);
    }
}

fn draw_explosions(gizmos: &mut Gizmos, effects: &VisualEffects, now: f32) {
    for fx in &effects.explosions {
        let t = (now - fx.started) / EXPLOSION_DURATION;
        if !(0.0..=1.0).contains(&t) {
            continue;
        }
        let fade = 1.0 - t;
        let ease = ease_out(t);
        let iso = Isometry2d::from_translation(fx.pos);

        // 外层橙黄冲击环
        let ring = fx.radius * (0.15 + 0.95 * ease);
        gizmos
            .circle_2d(iso, ring, Color::srgba(1.0, 0.62, 0.20, 0.85 * fade))
            .resolution(theme::ring_resolution(ring));
        // 内层高温环
        let inner = fx.radius * (0.08 + 0.55 * ease);
        gizmos
            .circle_2d(iso, inner, Color::srgba(1.0, 0.86, 0.48, 0.72 * fade * fade))
            .resolution(theme::ring_resolution(inner));
        // 起爆瞬间的白热核心
        if t < 0.45 {
            let core = 1.0 - t / 0.45;
            let flash = fx.radius * 0.30 * (0.45 + 0.55 * core);
            gizmos
                .circle_2d(iso, flash, Color::srgba(1.0, 0.96, 0.80, 0.85 * core))
                .resolution(16);
        }

        // 放射状粒子：整数哈希给出确定性的方向与射程
        for i in 0..16u32 {
            let h = hash_u32(fx.seed ^ i.wrapping_mul(0x9E37_79B9));
            let angle = (h & 0xFFFF) as f32 / 65_536.0 * std::f32::consts::TAU;
            let spread = 0.55 + ((h >> 16) & 0xFF) as f32 / 255.0 * 0.75;
            let dir = Vec2::new(angle.cos(), angle.sin());
            let reach = fx.radius * spread * (0.15 + 0.85 * ease);
            let tail = fx.pos + dir * reach * 0.68;
            let head = fx.pos + dir * reach;
            gizmos.line_2d(
                tail,
                head,
                Color::srgba(1.0, 0.72 - 0.28 * t, 0.26, 0.9 * fade),
            );
            gizmos
                .circle_2d(
                    Isometry2d::from_translation(head),
                    0.045 + 0.045 * fade,
                    Color::srgba(1.0, 0.90, 0.65, 0.85 * fade),
                )
                .resolution(8);
        }
    }
}

fn draw_interceptors(gizmos: &mut Gizmos, effects: &VisualEffects, now: f32) {
    for fx in &effects.interceptors {
        let elapsed = now - fx.started;
        if elapsed < 0.0 || elapsed > fx.duration {
            continue;
        }
        let delta = fx.target - fx.origin;
        let fade = (1.0 - elapsed / fx.duration).clamp(0.0, 1.0);
        let perp = if delta.length_squared() > 1.0e-6 {
            Vec2::new(-delta.y, delta.x).normalize()
        } else {
            Vec2::Y
        };

        // 整条弹道的微弱残留轨迹
        gizmos.line_2d(fx.origin, fx.target, theme::team_alpha(fx.team, 0.16 * fade));

        // 曳光从 origin 飞向 target
        let travel = (elapsed / TRACER_TRAVEL_TIME).clamp(0.0, 1.0);
        let head = fx.origin + delta * travel;
        let tail = fx.origin + delta * (travel - 0.32).max(0.0);
        let glow = 0.45 * fade;
        gizmos.line_2d(tail + perp * 0.06, head + perp * 0.06, theme::team_alpha(fx.team, glow));
        gizmos.line_2d(tail - perp * 0.06, head - perp * 0.06, theme::team_alpha(fx.team, glow));
        gizmos.line_2d(tail, head, theme::team_alpha(fx.team, 0.95 * fade));
        let hot_tail = fx.origin + delta * (travel - 0.12).max(0.0);
        gizmos.line_2d(hot_tail, head, Color::srgba(1.0, 0.98, 0.92, 0.9 * fade));
        if travel < 1.0 {
            gizmos
                .circle_2d(
                    Isometry2d::from_translation(head),
                    0.13,
                    Color::srgba(1.0, 0.97, 0.90, 0.95),
                )
                .resolution(12);
        }

        // 命中闪光：目标处星芒 + 扩散环
        if fx.successful {
            let flash_elapsed = elapsed - TRACER_TRAVEL_TIME;
            if flash_elapsed >= 0.0 && flash_elapsed <= FLASH_TIME {
                let ft = flash_elapsed / FLASH_TIME;
                let finv = 1.0 - ft;
                let r = 0.25 + 1.40 * ease_out(ft);
                let iso = Isometry2d::from_translation(fx.target);
                gizmos
                    .circle_2d(iso, r, Color::srgba(1.0, 0.92, 0.72, 0.9 * finv))
                    .resolution(24);
                gizmos
                    .circle_2d(iso, r * 0.5, Color::srgba(1.0, 0.99, 0.95, 0.9 * finv))
                    .resolution(16);
                for k in 0..6 {
                    let angle = k as f32 * std::f32::consts::TAU / 6.0 + 0.26;
                    let dir = Vec2::new(angle.cos(), angle.sin());
                    gizmos.line_2d(
                        fx.target + dir * (r * 0.35),
                        fx.target + dir * (r * 1.25),
                        Color::srgba(1.0, 0.95, 0.80, 0.85 * finv),
                    );
                }
            }
        }
    }
}

fn draw_jamming_bursts(gizmos: &mut Gizmos, effects: &VisualEffects, now: f32) {
    for fx in &effects.jamming_bursts {
        let t = (now - fx.started) / JAMMING_BURST_DURATION;
        if !(0.0..=1.0).contains(&t) {
            continue;
        }
        let fade = 1.0 - t;
        let radius = fx.radius * (0.35 + 0.65 * ease_out(t));
        let iso = Isometry2d::from_translation(fx.pos);
        gizmos
            .circle_2d(iso, radius, theme::purple_alpha(0.70 * fade))
            .resolution(theme::ring_resolution(radius));
        gizmos
            .circle_2d(iso, radius * 0.72, theme::purple_alpha(0.35 * fade))
            .resolution(theme::ring_resolution(radius * 0.72));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_u32_is_deterministic_and_spreads_bits() {
        assert_eq!(hash_u32(1), hash_u32(1));
        let mut distinct = std::collections::HashSet::new();
        for i in 0..64u32 {
            assert!(distinct.insert(hash_u32(i)));
        }
    }

    #[test]
    fn prune_drops_expired_effects_only() {
        let mut effects = VisualEffects::default();
        effects.detection_pulses.push(DetectionPulse {
            pos: Vec2::ZERO,
            started: 0.0,
            duration: DETECTION_DURATION,
            start_radius: 0.3,
            end_radius: 3.0,
        });
        effects.explosions.push(ExplosionFx {
            pos: Vec2::ZERO,
            radius: 1.0,
            started: 0.5,
            seed: 7,
        });
        effects.prune(1.0);
        assert!(effects.detection_pulses.is_empty());
        assert_eq!(effects.explosions.len(), 1);
        effects.prune(1.2);
        assert!(effects.explosions.is_empty());
    }
}
