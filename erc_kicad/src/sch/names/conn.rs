//! Connections: KiCad's `SCH_CONNECTION`, how a label configures one, and how buses copy and match members

use super::super::bus::{Bus, GroupMember};
use super::{Conn, ConnId, Graph, Kind, Source};

impl Graph<'_> {
    pub(super) fn new_conn(&mut self, sheet: usize, has_parent: bool) -> ConnId {
        self.conns.push(Conn {
            kind: Kind::None,
            name: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            local_name: String::new(),
            local_prefix: String::new(),
            bus_prefix: String::new(),
            sheet,
            source: Source::None,
            has_parent,
            vector_index: None,
            members: Vec::new(),
        });
        self.conns.len() - 1
    }

    /// `ConfigureFromLabel`: `bus` is the label's bus, aliases resolved
    pub(super) fn configure(&mut self, c: ConnId, label: &str, bus: Option<&Bus>) {
        let (sheet, has_parent, prefix) = {
            let x = &mut self.conns[c];
            x.members.clear();
            x.name = label.to_owned();
            x.local_name = label.to_owned();
            x.local_prefix = x.prefix.clone();
            (x.sheet, x.has_parent, x.prefix.clone())
        };
        let member = |g: &mut Graph, name: &str, prefix: &str, index: Option<usize>| {
            let m = g.new_conn(sheet, has_parent);
            let x = &mut g.conns[m];
            x.kind = Kind::Net;
            x.prefix = prefix.to_owned();
            x.name = name.to_owned();
            x.local_name = name.to_owned();
            x.local_prefix = prefix.to_owned();
            x.vector_index = index;
            m
        };
        match bus {
            Some(Bus::Vector { members, .. }) => {
                let ms = members
                    .iter()
                    .enumerate()
                    .map(|(i, n)| member(self, n, &prefix, Some(i)))
                    .collect();
                let x = &mut self.conns[c];
                x.kind = Kind::Vector;
                x.members = ms;
            }
            Some(Bus::Group {
                prefix: group,
                members,
            }) => {
                let p = if group.is_empty() {
                    String::new()
                } else {
                    format!("{group}.")
                };
                let mut ms = Vec::new();
                for m in members {
                    match m {
                        GroupMember::Net(n) => ms.push(member(self, n, &p, None)),
                        GroupMember::Vector { label, members } => {
                            let v = member(self, label, &p, None);
                            let inner = members
                                .iter()
                                .enumerate()
                                .map(|(i, n)| member(self, n, &p, Some(i)))
                                .collect();
                            let x = &mut self.conns[v];
                            x.kind = Kind::Vector;
                            x.members = inner;
                            ms.push(v);
                        }
                    }
                }
                let x = &mut self.conns[c];
                x.kind = Kind::Group;
                x.bus_prefix = group.clone();
                x.members = ms;
            }
            None => self.conns[c].kind = Kind::Net,
        }
    }

    /// `SetDriver`, for the connection and its members
    pub(super) fn set_source(&mut self, c: ConnId, src: Source) {
        self.conns[c].source = src;
        for m in self.conns[c].members.clone() {
            self.set_source(m, src);
        }
    }

    /// `Name(true)`: the name without the sheet path
    pub(super) fn bare(&self, c: ConnId) -> String {
        let x = &self.conns[c];
        if x.name.is_empty() {
            return "<NO NET>".to_owned();
        }
        format!("{}{}{}", x.prefix, x.name, x.suffix)
    }

    /// `Name()`: the full name
    pub(super) fn full(&self, c: ConnId) -> String {
        let x = &self.conns[c];
        let path = x.has_parent
            && x.kind != Kind::None
            && match x.source {
                Source::GlobalLabel | Source::Pin => false,
                Source::PowerPin { local } => local,
                Source::None | Source::Label => true,
            };
        if path {
            format!("{}{}", self.insts[x.sheet].path, self.bare(c))
        } else {
            self.bare(c)
        }
    }

    pub(super) fn is_bus(&self, c: ConnId) -> bool {
        matches!(self.conns[c].kind, Kind::Vector | Kind::Group)
    }

    /// `Clone`: `dst` takes the name, sheet and members of `src`
    pub(super) fn clone_into(&mut self, dst: ConnId, src: ConnId) {
        if dst == src {
            return;
        }
        let s = self.conns[src].clone();
        let orig = self.conns[dst].kind;
        {
            let d = &mut self.conns[dst];
            d.source = s.source;
            d.sheet = s.sheet;
            d.name = s.name.clone();
            d.kind = s.kind;
            if d.local_name.is_empty() {
                d.local_name = s.local_name.clone();
                d.local_prefix = s.prefix.clone();
            }
            d.prefix = s.prefix.clone();
            d.suffix = s.suffix.clone();
        }
        let dm = self.conns[dst].members.clone();
        match (orig, s.kind) {
            (Kind::Vector, Kind::Vector) | (Kind::Group, Kind::Group) if !dm.is_empty() => {
                if s.kind == Kind::Vector {
                    for (&a, &b) in dm.iter().zip(&s.members) {
                        self.clone_into(a, b);
                    }
                } else {
                    for &a in &dm {
                        let found = s
                            .members
                            .iter()
                            .copied()
                            .find(|&b| self.conns[b].local_name == self.conns[a].local_name);
                        if let Some(b) = found {
                            self.clone_into(a, b);
                        }
                    }
                }
            }
            (_, Kind::Vector | Kind::Group) => {
                let ms = s
                    .members
                    .iter()
                    .map(|&b| self.clone_member(dst, b))
                    .collect();
                self.conns[dst].members = ms;
            }
            _ => {}
        }
    }

    pub(super) fn clone_member(&mut self, parent: ConnId, src: ConnId) -> ConnId {
        let (sheet, has_parent) = (self.conns[parent].sheet, self.conns[parent].has_parent);
        let m = self.new_conn(sheet, has_parent);
        self.clone_into(m, src);
        self.conns[m].vector_index = self.conns[src].vector_index;
        m
    }

    /// A copy not attached to an item (`SCH_CONNECTION( SCH_CONNECTION& )`)
    pub(super) fn copy(&mut self, src: ConnId) -> ConnId {
        let c = self.new_conn(self.conns[src].sheet, false);
        self.clone_into(c, src);
        c
    }

    /// `matchBusMember`
    pub(super) fn match_member(&self, bus: ConnId, search: ConnId) -> Option<ConnId> {
        let b = &self.conns[bus];
        let s = &self.conns[search];
        match b.kind {
            Kind::Vector => b
                .members
                .iter()
                .copied()
                .find(|&m| self.conns[m].vector_index == s.vector_index),
            Kind::Group => {
                let mut found = None;
                for &c in &b.members {
                    if self.conns[c].kind == Kind::Vector {
                        if let Some(&m) = self.conns[c]
                            .members
                            .iter()
                            .find(|&&m| self.conns[m].local_name == s.local_name)
                        {
                            found = Some(m);
                        }
                    } else if self.conns[c].local_name == s.local_name {
                        found = Some(c);
                        break;
                    }
                }
                if found.is_none()
                    && let Some(idx) = s.vector_index
                {
                    let flat: Vec<ConnId> = b
                        .members
                        .iter()
                        .flat_map(|&c| {
                            if self.conns[c].kind == Kind::Vector {
                                self.conns[c].members.clone()
                            } else {
                                vec![c]
                            }
                        })
                        .collect();
                    found = flat.get(idx).copied();
                }
                found
            }
            _ => None,
        }
    }
}
