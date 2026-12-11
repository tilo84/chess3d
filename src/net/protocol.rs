use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MoveDto {
    pub from: String,
    pub to: String,
    pub promo: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
pub enum ClientMsg {
    Hello { name: String },
    Move { m: MoveDto },
    Resign,
    SyncRequest,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "type")]
pub enum HostMsg {
    Welcome {
        host_color: String,
        moves: Vec<MoveDto>,
    },
    MoveApplied {
        m: MoveDto,
    },
    MoveRejected {
        reason: String,
    },
    GameOver {
        result: String,
    },
    Sync {
        fen: String,
        moves: Vec<MoveDto>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Announce {
    pub magic: String,
    pub name: String,
    pub port: u16,
    pub color: String,
}