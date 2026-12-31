//! WorldShift's Realistic Survival: stamina, the body's weight from what it eats, and what the bag
//! can carry. These are plain rules: the world feeds them the time that passed and what the player
//! did, and reads the results back. The caller runs them only in a Realistic Survival world.

/// Stamina a player starts with, and the most it holds.
pub const MAX_STAMINA: f32 = 100.0;
/// Below this a fainted player wakes up again.
pub const WAKE_AT: f32 = 20.0;
/// Body weight in kilograms: where it starts, and the limits it stays within.
pub const BODY_KG_START: f32 = 70.0;
pub const BODY_KG_MIN: f32 = 50.0;
pub const BODY_KG_MAX: f32 = 110.0;

/// Kilograms a food bite adds, per point of its nutrition.
const KG_PER_NUTRITION: f32 = 0.05;
/// Kilograms lost per second while starving, and drift back to the start weight per second when fed.
const KG_LOST_PER_SECOND_STARVING: f32 = 0.002;
const KG_DRIFT_PER_SECOND: f32 = 0.0005;

/// What the player is doing, which sets how fast stamina drains or comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Walking,
    Running,
    /// Breaking blocks, mining, hitting with tools.
    Working,
}

impl Activity {
    /// Stamina lost per second doing this (before the bag's weight counts).
    fn drain_per_second(self) -> f32 {
        match self {
            Activity::Idle | Activity::Walking => 0.0,
            Activity::Running => 4.0,
            Activity::Working => 1.5,
        }
    }

    /// Stamina won back per second doing this.
    fn regen_per_second(self) -> f32 {
        match self {
            Activity::Idle => 3.0,
            Activity::Walking => 1.0,
            Activity::Running | Activity::Working => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Survival {
    pub stamina: f32,
    pub fainted: bool,
    pub body_kg: f32,
}

impl Default for Survival {
    fn default() -> Self {
        Self {
            stamina: MAX_STAMINA,
            fainted: false,
            body_kg: BODY_KG_START,
        }
    }
}

/// Kilograms the bag can hold for a body of this weight: 20 plus 0.4 kg per kilogram of body.
pub fn carry_capacity(body_kg: f32) -> f32 {
    20.0 + body_kg * 0.4
}

/// Weight of one item of this id, in kilograms. Ids not listed weigh 0.1.
pub fn item_weight(id: &str) -> f32 {
    match id {
        // Tools and weapons are heavy.
        id if id.ends_with("_pickaxe")
            || id.ends_with("_axe")
            || id.ends_with("_shovel")
            || id.ends_with("_hoe") =>
        {
            1.5
        }
        id if id.ends_with("_sword") => 1.0,
        id if id.ends_with("_helmet")
            || id.ends_with("_chestplate")
            || id.ends_with("_leggings")
            || id.ends_with("_boots") =>
        {
            3.0
        }
        // Ingots and metal.
        "minecraft:iron_ingot" | "minecraft:gold_ingot" | "minecraft:copper_ingot" => 0.2,
        // Food weighs a little.
        id if id.ends_with("_bread") || id.ends_with("apple") || id.ends_with("_cooked_beef") => 0.2,
        _ => 0.1,
    }
}

impl Survival {
    /// Stamina, fainting and speed for one game tick (`dt` seconds) of this activity. `bag_kg` is
    /// what the bag holds now, which makes draining faster as it fills.
    pub fn tick(&mut self, dt: f32, activity: Activity, bag_kg: f32) {
        if self.fainted {
            self.regain(dt, activity.regen_per_second().max(3.0));
            if self.stamina >= WAKE_AT {
                self.fainted = false;
            }
            return;
        }
        let load = 1.0 + (bag_kg / carry_capacity(self.body_kg)).clamp(0.0, 1.0);
        let drain = activity.drain_per_second() * load;
        if drain > 0.0 {
            self.stamina = (self.stamina - drain * dt).max(0.0);
            if self.stamina <= 0.0 {
                self.fainted = true;
            }
        } else {
            self.regain(dt, activity.regen_per_second());
        }
    }

    fn regain(&mut self, dt: f32, per_second: f32) {
        self.stamina = (self.stamina + per_second * dt).min(MAX_STAMINA);
    }

    /// How fast the player moves now, as a share of normal: 0 when fainted, lower when tired or
    /// carrying a full bag.
    pub fn speed_factor(&self, bag_kg: f32) -> f32 {
        if self.fainted {
            return 0.0;
        }
        let tired = if self.stamina < 25.0 { 0.7 } else { 1.0 };
        let load = (bag_kg / carry_capacity(self.body_kg)).clamp(0.0, 1.0);
        tired * (1.0 - 0.3 * load)
    }

    /// Eating food of this nutrition (1 to 20 points in Minecraft) adds weight.
    pub fn eat(&mut self, nutrition: f32) {
        self.body_kg = (self.body_kg + nutrition.max(0.0) * KG_PER_NUTRITION).min(BODY_KG_MAX);
    }

    /// Weight over time: a starving body loses it, a fed one drifts back to the start weight.
    pub fn digest(&mut self, dt: f32, starving: bool) {
        if starving {
            self.body_kg = (self.body_kg - KG_LOST_PER_SECOND_STARVING * dt).max(BODY_KG_MIN);
        } else if self.body_kg > BODY_KG_START {
            self.body_kg = (self.body_kg - KG_DRIFT_PER_SECOND * dt).max(BODY_KG_START);
        } else {
            self.body_kg = (self.body_kg + KG_DRIFT_PER_SECOND * dt).min(BODY_KG_START);
        }
    }
}

/// How many of `count` items of this id the bag can still take, given what it holds now.
pub fn fits_in_bag(bag_kg: f32, body_kg: f32, id: &str, count: u32) -> u32 {
    fits_by_weight(bag_kg, body_kg, item_weight(id), count)
}

/// Same as `fits_in_bag`, for a caller that already knows one item's weight in kilograms.
pub fn fits_by_weight(bag_kg: f32, body_kg: f32, each_kg: f32, count: u32) -> u32 {
    let room = carry_capacity(body_kg) - bag_kg;
    if room <= 0.0 || each_kg <= 0.0 {
        return if each_kg <= 0.0 { count } else { 0 };
    }
    let by_weight = (room / each_kg).floor() as u32;
    by_weight.min(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn capacity_grows_with_body_weight() {
        assert!(close(carry_capacity(70.0), 48.0));
        assert!(carry_capacity(90.0) > carry_capacity(70.0));
    }

    #[test]
    fn running_drains_and_standing_still_regains() {
        let mut s = Survival::default();
        s.tick(1.0, Activity::Running, 0.0);
        assert!(s.stamina < MAX_STAMINA);
        let after_run = s.stamina;
        s.tick(1.0, Activity::Idle, 0.0);
        assert!(s.stamina > after_run);
    }

    #[test]
    fn a_full_bag_drains_faster() {
        let mut light = Survival::default();
        let mut heavy = Survival::default();
        light.tick(1.0, Activity::Running, 0.0);
        heavy.tick(1.0, Activity::Running, carry_capacity(70.0));
        assert!(heavy.stamina < light.stamina);
    }

    #[test]
    fn faints_at_zero_and_wakes_at_wake_at() {
        let mut s = Survival {
            stamina: 1.0,
            ..Survival::default()
        };
        s.tick(1.0, Activity::Running, 0.0);
        assert!(s.fainted);
        assert_eq!(s.speed_factor(0.0), 0.0);
        s.stamina = WAKE_AT;
        s.tick(0.0, Activity::Idle, 0.0);
        assert!(!s.fainted);
    }

    #[test]
    fn eating_adds_weight_and_is_capped() {
        let mut s = Survival::default();
        s.eat(20.0);
        assert!(close(s.body_kg, 71.0));
        s.body_kg = BODY_KG_MAX;
        s.eat(20.0);
        assert!(close(s.body_kg, BODY_KG_MAX));
    }

    #[test]
    fn starving_loses_weight_and_fed_drifts_back() {
        let mut s = Survival {
            body_kg: 80.0,
            ..Survival::default()
        };
        s.digest(10.0, true);
        assert!(s.body_kg < 80.0);
        let mut f = Survival {
            body_kg: 80.0,
            ..Survival::default()
        };
        f.digest(10.0, false);
        assert!(f.body_kg < 80.0 && f.body_kg > BODY_KG_START);
    }

    #[test]
    fn the_bag_stops_taking_items_when_full() {
        assert_eq!(fits_in_bag(0.0, 70.0, "minecraft:cobblestone", 64), 64);
        assert_eq!(fits_in_bag(carry_capacity(70.0), 70.0, "minecraft:cobblestone", 64), 0);
        assert!(fits_in_bag(0.0, 70.0, "minecraft:iron_pickaxe", 10) <= 10);
    }
}
