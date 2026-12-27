//! 全军通用 ECS 组件契约层。
//!
//! 所有涉及战斗、寻路、雷达与拦截的数值都使用 `fixed::types::I32F32`，
//! 禁止在本文件以及任何模拟/战斗逻辑中使用原生浮点数。

use bevy::prelude::*;
use fixed::types::I32F32;

/// 蓝方（玩家）阵营编号。
pub const TEAM_BLUE: u8 = 0;
/// 红方（敌方 AI）阵营编号。
pub const TEAM_RED: u8 = 1;

/// 战场网格坐标（列，行）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridCell {
    pub x: u16,
    pub y: u16,
}

impl GridCell {
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }
}

/// 定点数二维世界坐标（单位：网格格数）。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PositionFixed {
    pub x: I32F32,
    pub y: I32F32,
}

impl PositionFixed {
    pub const ZERO: Self = Self {
        x: I32F32::ZERO,
        y: I32F32::ZERO,
    };

    pub fn new(x: I32F32, y: I32F32) -> Self {
        Self { x, y }
    }

    pub fn from_ints(x: i32, y: i32) -> Self {
        Self {
            x: I32F32::from_num(x),
            y: I32F32::from_num(y),
        }
    }

    /// 与 `other` 的距离平方，用于避免开方的范围比较。
    pub fn distance_squared(self, other: Self) -> I32F32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    pub fn distance(self, other: Self) -> I32F32 {
        self.distance_squared(other).sqrt()
    }

    pub fn length(self) -> I32F32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// 单位向量；零向量返回 `Self::ZERO`。
    pub fn normalized_or_zero(self) -> Self {
        let len = self.length();
        if len > I32F32::ZERO {
            Self {
                x: self.x / len,
                y: self.y / len,
            }
        } else {
            Self::ZERO
        }
    }

    /// 线性插值。
    pub fn lerp(self, other: Self, t: I32F32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
        }
    }
}

/// 定点数二维速度（单位：世界单位 / 固定 tick）。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VelocityFixed {
    pub x: I32F32,
    pub y: I32F32,
}

impl VelocityFixed {
    pub const ZERO: Self = Self {
        x: I32F32::ZERO,
        y: I32F32::ZERO,
    };

    pub fn new(x: I32F32, y: I32F32) -> Self {
        Self { x, y }
    }

    pub fn speed(self) -> I32F32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

/// 阵营标识：0 = 蓝方，1 = 红方。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TeamId(pub u8);

impl TeamId {
    pub const BLUE: Self = Self(TEAM_BLUE);
    pub const RED: Self = Self(TEAM_RED);

    pub fn enemy(self) -> Self {
        Self(1 - self.0)
    }

    pub fn is_blue(self) -> bool {
        self.0 == TEAM_BLUE
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// 生命值。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Health {
    pub current: i32,
    pub max: i32,
}

impl Health {
    pub fn new(max: i32) -> Self {
        Self { current: max, max }
    }

    pub fn is_alive(self) -> bool {
        self.current > 0
    }

    pub fn apply_damage(&mut self, amount: i32) {
        self.current = (self.current - amount).max(0);
    }

    pub fn ratio_bits(&self) -> I32F32 {
        if self.max <= 0 {
            I32F32::ZERO
        } else {
            I32F32::from_num(self.current) / I32F32::from_num(self.max)
        }
    }
}

/// 隐身特征值：数值越高越难被探测（1.0 为普通目标）。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StealthSignature(pub I32F32);

impl Default for StealthSignature {
    fn default() -> Self {
        Self(I32F32::from_num(1))
    }
}

/// 单位占用的算力。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComputeCost(pub u32);

/// 单位类型。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnitKind {
    ReconDrone,
    LoiteringMunition,
    CuasTurret,
    SamSite,
    Jammer,
    Radar,
    CommandPost,
}

impl UnitKind {
    pub const ALL: [UnitKind; 7] = [
        UnitKind::ReconDrone,
        UnitKind::LoiteringMunition,
        UnitKind::CuasTurret,
        UnitKind::SamSite,
        UnitKind::Jammer,
        UnitKind::Radar,
        UnitKind::CommandPost,
    ];

    pub fn name(self) -> &'static str {
        match self {
            UnitKind::ReconDrone => "Recon Drone",
            UnitKind::LoiteringMunition => "Loitering Munition",
            UnitKind::CuasTurret => "CIWS Turret",
            UnitKind::SamSite => "SAM Site",
            UnitKind::Jammer => "EW Jammer",
            UnitKind::Radar => "Radar Station",
            UnitKind::CommandPost => "Command Post",
        }
    }

    /// 空中单位不受地形阻挡。
    pub fn is_air(self) -> bool {
        matches!(self, UnitKind::ReconDrone | UnitKind::LoiteringMunition)
    }

    /// 可移动单位。
    pub fn is_mobile(self) -> bool {
        matches!(self, UnitKind::ReconDrone | UnitKind::LoiteringMunition)
    }

    /// 每 tick 最大移动距离（世界单位 / tick）。
    pub fn base_speed_per_tick(self) -> I32F32 {
        match self {
            UnitKind::ReconDrone => I32F32::from_num(12) / I32F32::from_num(64),
            UnitKind::LoiteringMunition => I32F32::from_num(19) / I32F32::from_num(64),
            _ => I32F32::ZERO,
        }
    }

    pub fn max_health(self) -> i32 {
        match self {
            UnitKind::ReconDrone => 30,
            UnitKind::LoiteringMunition => 8,
            UnitKind::CuasTurret => 120,
            UnitKind::SamSite => 150,
            UnitKind::Jammer => 80,
            UnitKind::Radar => 90,
            UnitKind::CommandPost => 300,
        }
    }

    pub fn stealth(self) -> I32F32 {
        match self {
            UnitKind::ReconDrone => I32F32::from_num(6) / I32F32::from_num(10),
            UnitKind::LoiteringMunition => I32F32::from_num(9) / I32F32::from_num(10),
            UnitKind::CuasTurret => I32F32::from_num(1),
            UnitKind::SamSite => I32F32::from_num(12) / I32F32::from_num(10),
            UnitKind::Jammer => I32F32::from_num(8) / I32F32::from_num(10),
            UnitKind::Radar => I32F32::from_num(1),
            UnitKind::CommandPost => I32F32::from_num(12) / I32F32::from_num(10),
        }
    }

    pub fn compute_cost(self) -> u32 {
        match self {
            UnitKind::ReconDrone => 2,
            UnitKind::LoiteringMunition => 1,
            UnitKind::CuasTurret => 4,
            UnitKind::SamSite => 6,
            UnitKind::Jammer => 5,
            UnitKind::Radar => 4,
            UnitKind::CommandPost => 0,
        }
    }

    /// 传感器 / 武器作用半径（世界单位）。
    pub fn sensor_range(self) -> I32F32 {
        match self {
            UnitKind::ReconDrone => I32F32::from_num(11),
            UnitKind::LoiteringMunition => I32F32::from_num(4),
            UnitKind::CuasTurret => I32F32::from_num(7),
            UnitKind::SamSite => I32F32::from_num(15),
            UnitKind::Jammer => I32F32::from_num(9),
            UnitKind::Radar => I32F32::from_num(18),
            UnitKind::CommandPost => I32F32::from_num(6),
        }
    }

    /// 电子干扰半径（仅 Jammer 有效）。
    pub fn jamming_radius(self) -> I32F32 {
        match self {
            UnitKind::Jammer => I32F32::from_num(9),
            _ => I32F32::ZERO,
        }
    }
}

/// 单位每 tick 的移动速度上限。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveSpeed(pub I32F32);

/// 寻路目标网格；没有该组件视为原地待命。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveGoal {
    pub cell: GridCell,
}

/// UI 选中标记，由 UI 层写入、渲染层读取高亮。
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selected;

/// 便捷构造：按单位种类生成标准属性组件包。
#[derive(Bundle)]
pub struct UnitBundle {
    pub kind: UnitKind,
    pub position: PositionFixed,
    pub velocity: VelocityFixed,
    pub team: TeamId,
    pub health: Health,
    pub stealth: StealthSignature,
    pub compute: ComputeCost,
    pub speed: MoveSpeed,
}

impl UnitBundle {
    pub fn new(kind: UnitKind, team: TeamId, position: PositionFixed) -> Self {
        Self {
            kind,
            position,
            velocity: VelocityFixed::ZERO,
            team,
            health: Health::new(kind.max_health()),
            stealth: StealthSignature(kind.stealth()),
            compute: ComputeCost(kind.compute_cost()),
            speed: MoveSpeed(kind.base_speed_per_tick()),
        }
    }
}
