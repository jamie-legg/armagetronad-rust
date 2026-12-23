//! Game settings the simulation needs, by their Armagetron names.
//! Defaults are those of the 0.2.9 `settings.cfg`.

pub enum Slot<'a> { F(&'a mut f64), I(&'a mut i32), B(&'a mut bool), S(&'a mut String) }

macro_rules! settings {
    ($($f:ident $k:ident $t:ty = $d:expr, $n:literal;)*) => {
        #[derive(Clone)]
        pub struct Settings { $(pub $f: $t,)* }
        impl Default for Settings { fn default() -> Self { Settings { $($f: $d.into(),)* } } }
        impl Settings {
            pub fn slot(&mut self, name: &str) -> Option<Slot<'_>> {
                match name { $($n => Some(Slot::$k(&mut self.$f)),)* _ => None }
            }
        }
    };
}
settings! {
    speed F f64 = 30.0, "CYCLE_SPEED";
    speed_min F f64 = 0.25, "CYCLE_SPEED_MIN";
    charity I i32 = 0, "PING_CHARITY_SERVER";
    lag_offset F f64 = 0.0, "LAG_OFFSET_SERVER";
    chat_len I i32 = 80, "SPAM_MAXLEN";
    vote_time F f64 = 300.0, "VOTING_TIMEOUT";
    vote_time_each F f64 = 0.0, "VOTING_TIMEOUT_PER_VOTER";
    speed_max F f64 = 0.0, "CYCLE_SPEED_MAX";
    decay_below F f64 = 5.0, "CYCLE_SPEED_DECAY_BELOW";
    decay_above F f64 = 0.1, "CYCLE_SPEED_DECAY_ABOVE";
    start_speed F f64 = 20.0, "CYCLE_START_SPEED";
    accel F f64 = 10.0, "CYCLE_ACCEL";
    accel_self F f64 = 1.0, "CYCLE_ACCEL_SELF";
    accel_team F f64 = 1.0, "CYCLE_ACCEL_TEAM";
    accel_enemy F f64 = 1.0, "CYCLE_ACCEL_ENEMY";
    accel_rim F f64 = 0.0, "CYCLE_ACCEL_RIM";
    accel_slingshot F f64 = 1.0, "CYCLE_ACCEL_SLINGSHOT";
    accel_tunnel F f64 = 1.0, "CYCLE_ACCEL_TUNNEL";
    accel_offset F f64 = 2.0, "CYCLE_ACCEL_OFFSET";
    wall_near F f64 = 6.0, "CYCLE_WALL_NEAR";
    boost_self F f64 = 0.0, "CYCLE_BOOST_SELF";
    boost_team F f64 = 0.0, "CYCLE_BOOST_TEAM";
    boost_enemy F f64 = 0.0, "CYCLE_BOOST_ENEMY";
    boost_rim F f64 = 0.0, "CYCLE_BOOST_RIM";
    boostf_self F f64 = 1.0, "CYCLE_BOOSTFACTOR_SELF";
    boostf_team F f64 = 1.0, "CYCLE_BOOSTFACTOR_TEAM";
    boostf_enemy F f64 = 1.0, "CYCLE_BOOSTFACTOR_ENEMY";
    boostf_rim F f64 = 1.0, "CYCLE_BOOSTFACTOR_RIM";
    brake F f64 = 30.0, "CYCLE_BRAKE";
    brake_refill F f64 = 0.1, "CYCLE_BRAKE_REFILL";
    brake_deplete F f64 = 1.0, "CYCLE_BRAKE_DEPLETE";
    delay F f64 = 0.1, "CYCLE_DELAY";
    delay_timebased F f64 = 1.0, "CYCLE_DELAY_TIMEBASED";
    delay_db F f64 = 1.0, "CYCLE_DELAY_DOUBLEBIND_BONUS";
    turn_factor F f64 = 0.95, "CYCLE_TURN_SPEED_FACTOR";
    turn_memory I i32 = 3, "CYCLE_TURN_MEMORY";
    rubber F f64 = 1.0, "CYCLE_RUBBER";
    ping_rubber F f64 = 3.0, "CYCLE_PING_RUBBER";
    rubber_timebased F f64 = 0.0, "CYCLE_RUBBER_TIMEBASED";
    rubber_speed F f64 = 40.0, "CYCLE_RUBBER_SPEED";
    rubber_time F f64 = 10.0, "CYCLE_RUBBER_TIME";
    rubber_delay F f64 = 0.0, "CYCLE_RUBBER_DELAY";
    rubber_delay_bonus F f64 = 0.5, "CYCLE_RUBBER_DELAY_BONUS";
    rubber_wall_shrink F f64 = 0.0, "CYCLE_RUBBER_WALL_SHRINK";
    mind F f64 = 0.001, "CYCLE_RUBBER_MINDISTANCE";
    mind_ratio F f64 = 0.0001, "CYCLE_RUBBER_MINDISTANCE_RATIO";
    mind_reservoir F f64 = 0.005, "CYCLE_RUBBER_MINDISTANCE_RESERVOIR";
    mind_unprepared F f64 = 0.005, "CYCLE_RUBBER_MINDISTANCE_UNPREPARED";
    mind_preparation F f64 = 0.2, "CYCLE_RUBBER_MINDISTANCE_PREPARATION";
    minadjust F f64 = 0.05, "CYCLE_RUBBER_MINADJUST";
    malus_turn F f64 = 0.0, "CYCLE_RUBBER_MALUS_TURN";
    malus_time F f64 = 5.0, "CYCLE_RUBBER_MALUS_TIME";
    dep_self B bool = true, "CYCLE_RUBBER_DEPLETE_SELF";
    dep_team B bool = true, "CYCLE_RUBBER_DEPLETE_TEAM";
    dep_enemy B bool = true, "CYCLE_RUBBER_DEPLETE_ENEMY";
    dep_rim B bool = true, "CYCLE_RUBBER_DEPLETE_RIM";
    dist_shrink F f64 = 0.0, "CYCLE_DIST_WALL_SHRINK";
    dist_shrink_off F f64 = 0.0, "CYCLE_DIST_WALL_SHRINK_OFFSET";
    walls_length F f64 = -1.0, "CYCLE_WALLS_LENGTH";
    walls_stay F f64 = 8.0, "CYCLE_WALLS_STAY_UP_DELAY";
    explosion F f64 = 4.0, "CYCLE_EXPLOSION_RADIUS";
    wall_time F f64 = 0.0, "CYCLE_WALL_TIME";
    invulnerable F f64 = 0.0, "CYCLE_INVULNERABLE_TIME";
    size_mult F f64 = 1.0, "REAL_ARENA_SIZE_FACTOR";
    speed_mult F f64 = 1.0, "REAL_CYCLE_SPEED_FACTOR";
    no_smart B bool = false, "CAMERA_FORBID_SMART";
    no_in B bool = false, "CAMERA_FORBID_IN";
    no_custom B bool = false, "CAMERA_FORBID_CUSTOM";
    no_server B bool = true, "CAMERA_FORBID_SERVER_CUSTOM";
    no_free B bool = false, "CAMERA_FORBID_FREE";
    no_follow B bool = false, "CAMERA_FORBID_FOLLOW";
    glance_over B bool = false, "CAMERA_OVERRIDE_CUSTOM_GLANCE";
    glance_over_sc B bool = false, "CAMERA_OVERRIDE_CUSTOM_GLANCE_SERVER_CUSTOM";
    no_glance B bool = false, "CAMERA_FORBID_CUSTOM_GLANCE";
    no_map B bool = false, "FORBID_HUD_MAP";
    sc_back F f64 = 30.0, "CAMERA_SERVER_CUSTOM_BACK";
    sc_rise F f64 = 20.0, "CAMERA_SERVER_CUSTOM_RISE";
    sc_back_s F f64 = 0.0, "CAMERA_SERVER_CUSTOM_BACK_FROMSPEED";
    sc_rise_s F f64 = 0.0, "CAMERA_SERVER_CUSTOM_RISE_FROMSPEED";
    sc_pitch F f64 = -0.7, "CAMERA_SERVER_CUSTOM_PITCH";
    sc_turn F f64 = -1.0, "CAMERA_SERVER_CUSTOM_TURN_SPEED";
    sc_turn180 F f64 = 4.0, "CAMERA_SERVER_CUSTOM_TURN_SPEED_180";
    sg_back F f64 = 30.0, "CAMERA_SERVER_GLANCE_BACK";
    sg_rise F f64 = 20.0, "CAMERA_SERVER_GLANCE_RISE";
    sg_back_s F f64 = 0.0, "CAMERA_SERVER_GLANCE_BACK_FROMSPEED";
    sg_rise_s F f64 = 0.0, "CAMERA_SERVER_GLANCE_RISE_FROMSPEED";
    sg_pitch F f64 = -0.7, "CAMERA_SERVER_GLANCE_PITCH";
    axes I i32 = 4, "ARENA_AXES";
    map_file S String = "Anonymous/polygon/regular/square-1.0.1.aamap.xml", "MAP_FILE";
    map_uri S String = "", "MAP_URI";
    plugins I i32 = 2, "RCL_PLUGINS_LEVEL";
    plugins_wanted S String = "", "RCL_PLUGINS_WANTED";
    plugins_ticket S String = "", "RCL_PLUGINS_TICKET";
    repo S String = "http://resource.armagetronad.net/resource/", "RESOURCE_REPOSITORY_SERVER";
}
impl Settings {
    /// The speed the gauge ends at.
    pub fn max_speed(&self) -> f64 {
        let wall = self.accel * self.accel_team.max(self.accel_enemy).max(self.accel_rim).max(0.0);
        let own = self.accel * self.accel_self;
        let most = wall.max((wall.max(own) + own) * self.accel_slingshot).max(wall * self.accel_tunnel) * (1.0 / self.accel_offset - 1.0 / (self.accel_offset + self.wall_near));
        let v = self.speed * (1.0 + most / (self.speed * self.decay_above).max(1e-6));
        (if self.speed_max > 0.0 { v.min(self.speed * self.speed_max) } else { v }) * self.speed_mult
    }
    /// Applies `NAME value` lines, the format of Armagetron's own .cfg files.
    pub fn apply(&mut self, text: &str) -> usize {
        let mut n = 0;
        for l in text.lines() {
            let mut it = l.split('#').next().unwrap_or("").trim().splitn(2, char::is_whitespace);
            let (Some(k), Some(v)) = (it.next(), it.next()) else { continue };
            let v = v.trim();
            // the config file holds exponents, the wire holds the multipliers themselves
            if k == "SIZE_FACTOR" || k == "SPEED_FACTOR" {
                if let Ok(x) = v.parse::<f64>() {
                    let m = 2f64.powf(x.clamp(-20.0, 20.0) / 2.0);
                    if k == "SIZE_FACTOR" { self.size_mult = m } else { self.speed_mult = m }
                    n += 1;
                }
                continue;
            }
            match self.slot(k) {
                Some(Slot::F(f)) => if let Ok(x) = v.parse::<f64>() { if x.is_finite() { *f = x; n += 1 } },
                Some(Slot::I(f)) => if let Ok(x) = v.parse() { *f = x; n += 1 },
                Some(Slot::B(f)) => { *f = v != "0"; n += 1 }
                Some(Slot::S(f)) => { *f = v.to_string(); n += 1 }
                None => {}
            }
        }
        n
    }
}
