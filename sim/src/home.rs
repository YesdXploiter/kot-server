//! A home from `content/homes.json`. The file stores the walls, door and chest once, and on reading each layout becomes a whole dungeon.

use serde::{Deserialize, Serialize};

use crate::{Dungeon, Graded};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "Row", into = "Row")]
pub struct Home {
    /// The number players know this home by.
    pub number: usize,
    /// The home without traps.
    pub bare: Dungeon,
    /// Sets of traps. The first layout of a set is what the owner gets the home with, the rest are how bots place the same traps.
    pub sets: Vec<Vec<Graded>>,
}

#[derive(Serialize, Deserialize)]
struct Row {
    number: usize,
    room: Vec<String>,
    objects: Vec<Vec<i32>>,
    sets: Vec<Vec<Plan>>,
}

#[derive(Serialize, Deserialize)]
struct Plan {
    traps: Vec<Vec<i32>>,
    way: Vec<i32>,
    difficulty: f64,
}

impl From<Row> for Home {
    fn from(Row { number, room, objects, sets }: Row) -> Home {
        let whole = |plan: Plan| {
            let dungeon = Dungeon { room: room.clone(), objects: [objects.clone(), plan.traps].concat(), way: plan.way };
            Graded { dungeon, difficulty: plan.difficulty }
        };
        let sets = sets.into_iter().map(|set| set.into_iter().map(whole).collect()).collect();
        Home { number, bare: Dungeon { room, objects, way: Vec::new() }, sets }
    }
}

impl From<Home> for Row {
    fn from(Home { number, bare, sets }: Home) -> Row {
        let still = bare.objects.len();
        let short = |plan: Graded| Plan { traps: plan.dungeon.objects[still..].to_vec(), way: plan.dungeon.way, difficulty: plan.difficulty };
        let sets = sets.into_iter().map(|set| set.into_iter().map(short).collect()).collect();
        Row { number, room: bare.room, objects: bare.objects, sets }
    }
}
