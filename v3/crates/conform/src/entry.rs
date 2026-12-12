//! Vectors of entering the network (spec `entry.md`): routing ids, the mainline
//! info-hash and KRPC messages, the Find, Found, Show, Meet and Met frames, the beacon
//! datagram, and what a meeting point keeps.

use crate::compute::{Out, b32, block, bytes, need, num, pair};
use crate::network::address_record;
use crate::text::{Block, hex};
use core::net::{IpAddr, SocketAddrV4};
use n333_dht::krpc::{self, Body, Message, Query, Response};
use n333_dht::route_id;
use n333_meet::{Board, Refusal};
use n333_msg::{Beacon, Find, Found, Meet, Met, Peer, Show};
use n333_wire::{Frame, Identity, Kind};

fn ip(b: &Block, key: &str) -> Result<IpAddr, String> {
    need(b, key)?.parse().map_err(|_| format!("input {key} is not an IP address"))
}

fn optional(b: &Block, key: &str) -> Result<Option<Vec<u8>>, String> {
    if need(b, key)? == "-" { Ok(None) } else { bytes(b, key).map(Some) }
}

/// A routing id: the hash of the masked address and r.
pub(crate) fn route(b: &Block) -> Out {
    Ok(vec![pair("route_id", hex(&route_id(ip(b, "ip")?, num(b, "r")?)))])
}

/// The mainline info-hash of a network.
pub(crate) fn info_hash(b: &Block) -> Out {
    Ok(vec![pair("info_hash", hex(&krpc::info_hash(&Identity(b32(b, "genesis")?))))])
}

fn id20(b: &Block, key: &str) -> Result<[u8; 20], String> {
    bytes(b, key)?.try_into().map_err(|_| format!("input {key} is not 20 bytes"))
}

/// A KRPC message: a `get_peers` or `announce_peer` query, or a response.
pub(crate) fn krpc(b: &Block) -> Out {
    let (tid, id) = (bytes(b, "tid")?, id20(b, "id")?);
    let body = match need(b, "message")? {
        "get_peers" => Body::Query { id, query: Query::GetPeers(id20(b, "info_hash")?) },
        "announce_peer" => Body::Query { id, query: Query::Announce { info_hash: id20(b, "info_hash")?, port: num(b, "port")?, token: bytes(b, "token")? } },
        "response" => {
            let node: SocketAddrV4 = need(b, "node")?.parse().map_err(|_| "node is IP:PORT")?;
            let value: SocketAddrV4 = need(b, "value")?.parse().map_err(|_| "value is IP:PORT")?;
            Body::Response(Response { id, nodes: vec![(id20(b, "node_id")?, node)], values: vec![value], token: Some(bytes(b, "token")?) })
        }
        other => return Err(format!("unknown KRPC message {other}")),
    };
    let wire = krpc::encode(&Message { tid, body });
    if krpc::decode(&wire).map(|m| krpc::encode(&m)) != Some(wire.clone()) {
        return Err("the message does not read back".into());
    }
    Ok(vec![pair("datagram", hex(&wire))])
}

/// A Find or Found frame.
pub(crate) fn find(b: &Block) -> Out {
    let target = b32(b, "target")?;
    let f = match need(b, "peer")? {
        "-" => Frame::of(Kind::Find.number(), &Find { target }),
        addr => Frame::of(
            Kind::Found.number(),
            &Found { target, peers: vec![Peer { identity: Identity(b32(b, "peer_identity")?), addr: addr.into() }], items: Vec::new() },
        ),
    };
    Ok(vec![pair("wire", hex(&f.to_bytes()))])
}

/// A Show frame: the identity a dialler expects at the address it dialled.
pub(crate) fn show(b: &Block) -> Out {
    let f = Frame::of(Kind::Show.number(), &Show { identity: Identity(b32(b, "identity")?) });
    Ok(vec![pair("wire", hex(&f.to_bytes()))])
}

/// A Meet or Met frame.
pub(crate) fn meet(b: &Block) -> Out {
    let f = match need(b, "genesis")? {
        "-" => Frame::of(Kind::Met.number(), &Met { records: vec![bytes(b, "record")?] }),
        _ => Frame::of(Kind::Meet.number(), &Meet { genesis: Identity(b32(b, "genesis")?), visit: optional(b, "visit")? }),
    };
    Ok(vec![pair("wire", hex(&f.to_bytes()))])
}

/// A beacon datagram.
pub(crate) fn beacon(b: &Block) -> Out {
    let d = Beacon { net: num(b, "net")?, genesis: Identity(b32(b, "genesis")?), identity: Identity(b32(b, "identity")?), port: num(b, "port")? };
    Ok(vec![pair("datagram", hex(&d.to_bytes()))])
}

/// Whether a meeting point keeps a visit: the record of the sample identity with
/// address `addr`, signed for network `signed_for`, left by a visitor from
/// `from` for network `genesis`.
pub(crate) fn visit(b: &Block) -> Out {
    let signed_for = Identity(b32(b, "signed_for")?);
    let (_, _, record) = address_record(b32(b, "seed")?, num(b, "epoch")?, need(b, "addr")?, &signed_for, b32(b, "randomness")?, None)?;
    let mut board = Board::new();
    let kept = board
        .visit(&Identity(b32(b, "genesis")?), ip(b, "from")?, &record, &mut |k, d, body, scheme, sig| n333_crypto::verify(k, d, body, scheme, sig).is_ok());
    let verdict = match kept {
        Ok(()) => "kept",
        Err(Refusal::Malformed) => "malformed",
        Err(Refusal::NotDialable) => "not-dialable",
        Err(Refusal::Signature) => "signature",
        Err(Refusal::OtherAddress) => "other-address",
    };
    Ok(vec![pair("verdict", verdict.into())])
}

/// The inputs of the entry reference vectors.
pub(crate) fn samples() -> Vec<Block> {
    let seed = hex(&[0x33; 32]);
    let (genesis, other) = (hex(&[0x51; 32]), hex(&[0x52; 32]));
    let mut out = Vec::new();
    for (addr, r) in [("192.0.2.1", 0u8), ("192.0.2.1", 7), ("192.0.2.200", 0), ("198.51.100.1", 0), ("2001:db8::1", 3), ("2001:db8:ffff::1", 3)] {
        out.push(block("route", &[("ip", addr.into()), ("r", r.to_string())]));
    }
    out.push(block("info_hash", &[("genesis", genesis.clone())]));
    let (tid, id, h) = (hex(b"aa"), hex(&[0x11; 20]), hex(&[0x22; 20]));
    out.push(block("krpc", &[("message", "get_peers".into()), ("tid", tid.clone()), ("id", id.clone()), ("info_hash", h.clone())]));
    out.push(block(
        "krpc",
        &[("message", "announce_peer".into()), ("tid", tid.clone()), ("id", id.clone()), ("info_hash", h), ("port", "3333".into()), ("token", "0102".into())],
    ));
    out.push(block(
        "krpc",
        &[
            ("message", "response".into()),
            ("tid", tid),
            ("id", id),
            ("node_id", hex(&[0x23; 20])),
            ("node", "192.0.2.9:6881".into()),
            ("value", "192.0.2.1:3333".into()),
            ("token", "0102".into()),
        ],
    ));
    out.push(block("find", &[("target", hex(&[0x44; 32])), ("peer", "-".into())]));
    out.push(block("find", &[("target", hex(&[0x44; 32])), ("peer", "192.0.2.1:3333".into()), ("peer_identity", hex(&[0x33; 32]))]));
    out.push(block("show", &[("identity", hex(&[0x33; 32]))]));
    out.push(block("meet", &[("genesis", genesis.clone()), ("visit", "-".into())]));
    out.push(block("meet", &[("genesis", genesis.clone()), ("visit", "0102".into())]));
    out.push(block("meet", &[("genesis", "-".into()), ("record", "0102".into())]));
    out.push(block("beacon", &[("net", "19980".into()), ("genesis", genesis.clone()), ("identity", hex(&[0x33; 32])), ("port", "3333".into())]));
    let r = hex(&[7u8; 32]);
    for (from, signed_for) in [("192.0.2.1", &genesis), ("192.0.2.2", &genesis), ("192.0.2.1", &other)] {
        out.push(block(
            "visit",
            &[
                ("seed", seed.clone()),
                ("epoch", "28125001".into()),
                ("addr", "192.0.2.1:3333".into()),
                ("signed_for", signed_for.clone()),
                ("genesis", genesis.clone()),
                ("from", from.into()),
                ("randomness", r.clone()),
            ],
        ));
    }
    out
}
