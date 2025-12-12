use anyhow::{Result, bail};
use pathfinding::directed::astar;
use rand::Rng;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerrainType {
    Flat,
    Forest,
    Mountains,
    Water,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colors {
    Red,
    Green,
    Blue,
    Yellow,
    Pink,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArmyType {
    Archers,
    Knights,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Buildings {
    Armory,
    Church,
}
pub struct Province {
    pub id: u32,
    pub terrain: TerrainType,
    pub owner_id: Option<u32>,
    pub building: Option<Buildings>,
}

pub struct Army {
    pub id: u32,
    pub army_type: ArmyType,
    pub health: u32,
    pub position: u32,
    pub target: u32,
    pub alone_in_province: u32,
}

pub struct Map {
    pub provinces: HashMap<u32, Province>,
    pub width: u32,
    pub height: u32,
}

pub struct Game {
    pub map: Map,
    pub countries: HashMap<u32, Country>,
}

pub struct Country {
    pub id: u32,
    pub color: Colors,
    pub flag: String,
    pub armies: HashMap<u32, Army>,
    pub vault: u32,
    pub at_war_with_ids: HashSet<u32>,
}

impl Map {
    pub fn generate(x: u32, y: u32) -> Self {
        let mut provinces = HashMap::new();
        let mut id_counter = 0;

        for _row in 0..y {
            for _col in 0..x {
                provinces.insert(id_counter, Province::generate(id_counter));
                id_counter += 1;
            }
        }

        Map {
            provinces,
            width: x,
            height: y,
        }
    }
    pub fn generate_default() -> Self {
        Map::generate(5, 5)
    }
    pub fn get_valid_neighboring_provinces(&self, id: u32) -> Vec<(u32, u32)> {
        let mut neighbours = vec![];
        let row = id / self.width;
        let col = id % self.width;

        let directions: Vec<(i32, i32)> = vec![(0, -1), (0, 1), (-1, 0), (1, 0)];
        directions.iter().for_each(|d| {
            let new_row = row as i32 + d.0;
            let new_col = col as i32 + d.1;
            if (new_col >= 0
                && new_row >= 0
                && new_col < self.width as i32
                && new_row < self.height as i32)
            {
                let new_pos = new_row * self.width as i32 + new_col;
                if self.provinces.get(&(new_pos as u32)).unwrap().terrain != TerrainType::Water {
                    neighbours.push((
                        new_pos as u32,
                        self.provinces
                            .get(&(new_pos as u32))
                            .unwrap()
                            .terrain
                            .get_cost(),
                    ));
                }
            }
        });
        neighbours
    }
}

impl Province {
    pub fn generate(id: u32) -> Self {
        let mut rng = rand::rng();

        let terrain = match rng.random_range(0..4) {
            0 => TerrainType::Flat,
            1 => TerrainType::Forest,
            2 => TerrainType::Mountains,
            _ => TerrainType::Water,
        };

        let owner_id = None;
        let building = None;
        Province {
            id,
            terrain,
            owner_id,
            building,
        }
    }
}
impl TerrainType {
    pub fn get_cost(&self) -> u32 {
        match self {
            Self::Flat => 1,
            Self::Forest => 2,
            Self::Mountains => 5,
            _ => u32::MAX,
        }
    }
}

impl Game {
    fn create_position_map(&self) -> HashMap<u32, HashMap<u32, Vec<u32>>> {
        let mut position_map: HashMap<u32, HashMap<u32, Vec<u32>>> = HashMap::new();

        for (country_id, country) in &self.countries {
            for (army_id, army) in &country.armies {
                position_map
                    .entry(army.position)
                    .or_default()
                    .entry(*country_id)
                    .or_default()
                    .push(*army_id);
            }
        }

        position_map
    }
    pub fn assign_owners(&mut self) {
        let mut rng = rand::rng();
        let country_ids: Vec<_> = self.countries.keys().cloned().collect();
        if country_ids.is_empty() {
            return;
        }
        for province in self.map.provinces.values_mut() {
            if province.terrain != TerrainType::Water {
                let random_index = rng.random_range(0..country_ids.len());
                if let Some(&selected_id) = country_ids.get(random_index) {
                    province.owner_id = Some(selected_id);
                }
            } else {
                province.owner_id = None;
            }
        }
    }
    pub fn declare_war(&mut self, aggressor_id: u32, target_id: u32) -> Result<String> {
        if aggressor_id == target_id {
            bail!("Can't be at war with yourself");
        }

        if !self.countries.contains_key(&aggressor_id) || !self.countries.contains_key(&target_id) {
            bail!("Country does not exist");
        }

        if let Some(c) = self.countries.get_mut(&aggressor_id) {
            if c.at_war_with_ids.contains(&target_id) {
                bail!("Wojna już trwa".to_string());
            }
            c.at_war_with_ids.insert(target_id);
        }

        if let Some(c) = self.countries.get_mut(&target_id) {
            c.at_war_with_ids.insert(aggressor_id);
        }

        Ok(format!(
            "Wojna wypowiedziana między {} a {}",
            aggressor_id, target_id
        ))
    }
    pub fn make_peace(&mut self, requester_id: u32, target_id: u32) -> Result<String> {
        if !self.countries.contains_key(&requester_id) || !self.countries.contains_key(&target_id) {
            bail!("Country does not exist");
        }
        if let Some(c) = self.countries.get_mut(&requester_id) {
            if !c.at_war_with_ids.remove(&target_id) {
                bail!("Aggressor says, there was no war".to_string());
            }
        }
        if let Some(c) = self.countries.get_mut(&target_id) {
            if !c.at_war_with_ids.remove(&requester_id) {
                bail!("Requester says, there was no war".to_string());
            }
        }
        Ok("We have peace!".to_string())
    }
    pub fn calculate_wars(&mut self) -> Result<String> {
        let position_map: HashMap<u32, HashMap<u32, Vec<u32>>> = self.create_position_map();

        let mut new_wars: Vec<String> = Vec::new();
        let mut used: HashSet<(u32, u32)> = HashSet::new();

        for (pos, armies_by_country) in position_map {
            if armies_by_country.len() <= 1 {
                continue;
            }

            let countries: Vec<u32> = armies_by_country.keys().cloned().collect();

            for i in 0..countries.len() {
                for j in (i + 1)..countries.len() {
                    let a = countries[i];
                    let b = countries[j];

                    let mut pair = (a, b);
                    if pair.0 > pair.1 {
                        pair = (b, a);
                    }

                    if used.contains(&pair) {
                        continue;
                    }
                    used.insert(pair);

                    match self.declare_war(a, b) {
                        Ok(msg) => new_wars.push(format!("War at pos {}: {}", pos, msg)),
                        Err(_) => {}
                    }
                }
            }
        }
        if new_wars.is_empty() {
            Ok("No new wars".to_string())
        } else {
            Ok(new_wars.join("\n"))
        }
    }
    pub fn calculate_damages(&mut self) -> Result<String> {
        // <Pos, <Country, Armies>>
        let position_map = self.create_position_map();

        let mut battle_log: Vec<String> = Vec::new();
        let mut dead_armies: Vec<(u32, u32)> = Vec::new(); // (country_id, army_id)

        for (pos, armies_by_country) in position_map {
            if armies_by_country.len() <= 1 {
                continue;
            }

            battle_log.push(format!("Battle at position {}!", pos));

            let countries: Vec<u32> = armies_by_country.keys().cloned().collect();

            let damage = 10;

            for attacker_country in &countries {
                for defender_country in &countries {
                    if attacker_country == defender_country {
                        continue;
                    }

                    let attacker_list = match armies_by_country.get(attacker_country) {
                        Some(list) => list,
                        None => continue,
                    };

                    let defender_list = match armies_by_country.get(defender_country) {
                        Some(list) => list,
                        None => continue,
                    };

                    let total_damage = attacker_list.len() as u32 * damage;

                    for defender_army_id in defender_list {
                        if let Some(defender_country_data) =
                            self.countries.get_mut(defender_country)
                        {
                            if let Some(defender_army) =
                                defender_country_data.armies.get_mut(defender_army_id)
                            {
                                if defender_army.health <= total_damage {
                                    defender_army.health = 0;
                                    dead_armies.push((*defender_country, *defender_army_id));
                                    battle_log.push(format!(
                                        "Army {} of country {} was destroyed!",
                                        defender_army_id, defender_country
                                    ));
                                } else {
                                    defender_army.health -= total_damage;
                                    battle_log.push(format!(
                                        "Army {} of country {} takes {} damage (hp: {})",
                                        defender_army_id,
                                        defender_country,
                                        total_damage,
                                        defender_army.health
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        for (country_id, army_id) in dead_armies {
            if let Some(country) = self.countries.get_mut(&country_id) {
                country.armies.remove(&army_id);
            }
        }

        if battle_log.is_empty() {
            Ok("No battles occurred".to_string())
        } else {
            Ok(battle_log.join("\n"))
        }
    }
    pub fn calculate_ownership_changes(&mut self) -> Result<String> {
        const REQUIRED: u32 = 3;
        let position_map: HashMap<u32, HashMap<u32, Vec<u32>>> = self.create_position_map();
        let mut log = Vec::new();

        for (pos, armies_by_country) in position_map {
            let province = match self.map.provinces.get_mut(&pos) {
                Some(p) => p,
                None => continue,
            };

            if armies_by_country.len() != 1 {
                for (country_id, army_ids) in &armies_by_country {
                    if let Some(country) = self.countries.get_mut(country_id) {
                        for army_id in army_ids {
                            if let Some(army) = country.armies.get_mut(army_id) {
                                army.alone_in_province = 0;
                            }
                        }
                    }
                }
                continue;
            }

            let (country_id, army_ids) = armies_by_country.into_iter().next().unwrap();
            let province_owner = province.owner_id;

            if Some(country_id) == province_owner {
                for army_id in army_ids {
                    if let Some(country) = self.countries.get_mut(&country_id) {
                        if let Some(army) = country.armies.get_mut(&army_id) {
                            army.alone_in_province = 0;
                        }
                    }
                }
                continue;
            }

            for army_id in &army_ids {
                if let Some(country) = self.countries.get_mut(&country_id) {
                    if let Some(army) = country.armies.get_mut(army_id) {
                        army.alone_in_province += 1;
                    }
                }
            }

            let mut max_ticks = 0;

            if let Some(country) = self.countries.get(&country_id) {
                for army_id in &army_ids {
                    if let Some(a) = country.armies.get(army_id) {
                        if a.alone_in_province > max_ticks {
                            max_ticks = a.alone_in_province;
                        }
                    }
                }
            }

            if max_ticks >= REQUIRED {
                province.owner_id = Some(country_id);
                log.push(format!(
                    "Province {} captured by country {}",
                    pos, country_id
                ));

                if let Some(country) = self.countries.get_mut(&country_id) {
                    for army_id in army_ids {
                        if let Some(a) = country.armies.get_mut(&army_id) {
                            a.alone_in_province = 0;
                        }
                    }
                }
            }
        }

        if log.is_empty() {
            Ok("No ownership changes.".to_string())
        } else {
            Ok(log.join("\n"))
        }
    }
    pub fn calculate_movements(&mut self) -> Result<String> {
        let position_map = self.create_position_map();
        let mut intended_moves = vec![];
        for (pos, armies_by_country) in position_map {
            for (country_id, armies) in armies_by_country {
                let country = self.countries.get(&country_id).unwrap();
                for army_id in armies {
                    let target = country.armies.get(&army_id).unwrap().target;
                    let path = astar::astar_bag(
                        &pos,
                        |v| self.map.get_valid_neighboring_provinces(*v),
                        |_| 0,
                        |v| *v == target,
                    );
                    if let Some(path_safe) = path {
                        intended_moves.push((country, army_id, path_safe));
                    }
                }
            }
        }
        // for (country, army_id, sol) in intended_moves {
        //     country.armies.get_mut(army_id).unwrap().position = sol.0.fir
        // }

        Ok("Ok".to_string())
    }
}
