//! From bytes to a [`Fiche`]: the JSON, the format (§ 10.4), the forms of the tables, then the
//! rules (`validate`). Lenient — a later minor — it ignores the fields it does not know and keeps
//! the values of open lists it does not know; strict, both are defects.

use crate::json::{self, Json};
use crate::model::*;
use crate::validate;
use crate::{Catalogue, FORMAT, MAJOR, Reading, Reason, Refusal, Rule};

pub(crate) fn decode_with(bytes: &[u8], catalogue: &Catalogue) -> Result<Reading, Refusal> {
    let doc = json::parse(bytes).map_err(|e| {
        Refusal::new(
            Reason::Corrupt,
            "",
            format!("the JSON does not read: {} at byte {}", e.what, e.offset),
        )
    })?;
    let minor = format_of(&doc, FORMAT, "format_version")?;
    scan(&doc, "")?;
    let cx = Cx {
        lenient: minor > catalogue.minor,
    };
    let fiche = fiche(&doc, &cx)?;
    let required: Vec<Kind> = catalogue
        .kinds
        .iter()
        .filter(|(_, since)| *since <= minor)
        .map(|(k, _)| k.clone())
        .collect();
    validate::validate(&fiche, !cx.lenient, &required)?;
    let kinds_after_its_format = catalogue
        .kinds
        .iter()
        .filter(|(_, since)| *since > minor)
        .map(|(k, _)| k.clone())
        .collect();
    Ok(Reading {
        fiche,
        minor,
        kinds_after_its_format,
    })
}

/// The minor of a document of `format` at this crate's major; another format, a version that is
/// not one, or another major: incompatible (§ 10.4, point 1). A reader does not read « what it
/// recognises » of it.
pub(crate) fn format_of(doc: &Json, format: &str, version_key: &str) -> Result<u32, Refusal> {
    let incompatible = |detail: String| Refusal::new(Reason::Incompatible, "", detail);
    let Json::Object(entries) = doc else {
        return Err(incompatible("the document is not an object".into()));
    };
    let get = |k: &str| entries.iter().find(|(key, _)| key == k).map(|(_, v)| v);
    match get("format") {
        Some(Json::String(f)) if f == format => {}
        Some(Json::String(f)) => return Err(incompatible(format!("format {f:?}, not {format:?}"))),
        _ => return Err(incompatible(format!("no format {format:?}"))),
    }
    let Some(Json::String(version)) = get(version_key) else {
        return Err(incompatible(format!("no {version_key}")));
    };
    let parsed = version.split_once('.').and_then(|(ma, mi)| {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if digits(ma) && digits(mi) {
            Some((ma.parse::<u32>().ok()?, mi.parse::<u32>().ok()?))
        } else {
            None
        }
    });
    match parsed {
        Some((major, minor)) if major == MAJOR => Ok(minor),
        Some((major, _)) => Err(incompatible(format!(
            "major {major}, this reader's is {MAJOR}"
        ))),
        None => Err(incompatible(format!(
            "{version_key} {version:?} is not <major>.<minor>"
        ))),
    }
}

/// The rules that hold over the whole document, known fields or not: no `null` (§ 2, rule 1), no
/// number that is not finite (rule 3).
pub(crate) fn scan(j: &Json, at: &str) -> Result<(), Refusal> {
    match j {
        Json::Null => Err(Refusal::invalid(
            Rule::NoNull,
            at,
            "null: what may be missing is an object with its state",
        )),
        Json::Number(text) if !json::real_of(text).is_finite() => Err(Refusal::invalid(
            Rule::FiniteNumbers,
            at,
            format!("{text} is not a finite number"),
        )),
        Json::Array(items) => items
            .iter()
            .enumerate()
            .try_for_each(|(i, v)| scan(v, &format!("{at}[{i}]"))),
        Json::Object(entries) => entries.iter().try_for_each(|(k, v)| scan(v, &join(at, k))),
        _ => Ok(()),
    }
}

pub(crate) struct Cx {
    pub lenient: bool,
}

fn join(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_owned()
    } else {
        format!("{at}.{key}")
    }
}

fn form(section: &'static str, at: &str, detail: impl Into<String>) -> Refusal {
    Refusal::invalid(Rule::Form(section), at, detail)
}

/// An object being read: the fields taken, and at the end the fields left over.
pub(crate) struct Obj<'a> {
    at: String,
    entries: &'a [(String, Json)],
    used: Vec<bool>,
    lenient: bool,
    section: &'static str,
}

impl<'a> Obj<'a> {
    pub(crate) fn new(
        j: &'a Json,
        at: &str,
        cx: &Cx,
        section: &'static str,
    ) -> Result<Self, Refusal> {
        match j {
            Json::Object(entries) => Ok(Obj {
                at: at.to_owned(),
                entries,
                used: vec![false; entries.len()],
                lenient: cx.lenient,
                section,
            }),
            _ => Err(form(section, at, "an object expected")),
        }
    }

    fn path(&self, key: &str) -> String {
        join(&self.at, key)
    }

    pub(crate) fn opt(&mut self, key: &str) -> Option<(&'a Json, String)> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        self.used[i] = true;
        Some((&self.entries[i].1, self.path(key)))
    }

    pub(crate) fn req(&mut self, key: &str) -> Result<(&'a Json, String), Refusal> {
        self.opt(key).ok_or_else(|| {
            Refusal::invalid(
                Rule::NoDefault,
                &self.path(key),
                "a required field is absent",
            )
        })
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    /// The fields whose key begins with `prefix`.
    fn prefixed(&mut self, prefix: &str) -> Vec<(&'a str, &'a Json, String)> {
        let mut out = Vec::new();
        for (i, (k, v)) in self.entries.iter().enumerate() {
            if k.starts_with(prefix) {
                self.used[i] = true;
                out.push((k.as_str(), v, self.path(k)));
            }
        }
        out
    }

    /// Strict, a field left over is a defect: the format of this minor does not have it.
    pub(crate) fn finish(self) -> Result<(), Refusal> {
        if self.lenient {
            return Ok(());
        }
        match self.used.iter().position(|u| !u) {
            Some(i) => Err(form(
                "§ 10.4",
                &self.path(&self.entries[i].0),
                "a field the format 1.0 does not have",
            )),
            None => Ok(()),
        }
    }

    fn req_str(&mut self, key: &str) -> Result<String, Refusal> {
        let (j, at) = self.req(key)?;
        string(j, &at, self.section)
    }

    fn req_real(&mut self, key: &str) -> Result<f64, Refusal> {
        let (j, at) = self.req(key)?;
        real(j, &at, self.section)
    }

    fn req_unsigned(&mut self, key: &str) -> Result<u64, Refusal> {
        let (j, at) = self.req(key)?;
        unsigned(j, &at, self.section)
    }

    fn req_mesure(&mut self, key: &str, cx: &Cx) -> Result<Mesure, Refusal> {
        let (j, at) = self.req(key)?;
        mesure(j, &at, cx)
    }

    fn req_sha(&mut self, key: &str) -> Result<Sha256, Refusal> {
        let (j, at) = self.req(key)?;
        sha(j, &at, self.section)
    }

    /// The discriminant, `state` or `kind`.
    fn tag(&mut self, key: &str) -> Result<(String, String), Refusal> {
        let (j, at) = self.req(key)?;
        Ok((string(j, &at, self.section)?, at))
    }
}

fn string(j: &Json, at: &str, section: &'static str) -> Result<String, Refusal> {
    match j {
        Json::String(s) => Ok(s.clone()),
        _ => Err(form(section, at, "a string expected")),
    }
}

fn real(j: &Json, at: &str, section: &'static str) -> Result<f64, Refusal> {
    match j {
        Json::Number(t) => Ok(json::real_of(t)),
        _ => Err(form(section, at, "a number expected")),
    }
}

fn unsigned(j: &Json, at: &str, section: &'static str) -> Result<u64, Refusal> {
    match j {
        Json::Number(t) => json::unsigned_of(t)
            .ok_or_else(|| form(section, at, format!("{t} is not a non-negative integer"))),
        _ => Err(form(section, at, "an integer expected")),
    }
}

fn boolean(j: &Json, at: &str, section: &'static str) -> Result<bool, Refusal> {
    match j {
        Json::Bool(b) => Ok(*b),
        _ => Err(form(section, at, "true or false expected")),
    }
}

fn array<'a>(j: &'a Json, at: &str, section: &'static str) -> Result<&'a [Json], Refusal> {
    match j {
        Json::Array(items) => Ok(items),
        _ => Err(form(section, at, "a list expected")),
    }
}

fn items<'a, T>(
    j: &'a Json,
    at: &str,
    section: &'static str,
    mut each: impl FnMut(&'a Json, &str) -> Result<T, Refusal>,
) -> Result<Vec<T>, Refusal> {
    array(j, at, section)?
        .iter()
        .enumerate()
        .map(|(i, item)| each(item, &format!("{at}[{i}]")))
        .collect()
}

fn strings(j: &Json, at: &str, section: &'static str) -> Result<Vec<String>, Refusal> {
    items(j, at, section, |item, at| string(item, at, section))
}

fn reals(j: &Json, at: &str, section: &'static str) -> Result<Vec<f64>, Refusal> {
    items(j, at, section, |item, at| real(item, at, section))
}

fn sha(j: &Json, at: &str, section: &'static str) -> Result<Sha256, Refusal> {
    let s = string(j, at, section)?;
    Sha256::parse(&s).ok_or_else(|| form(section, at, "64 lowercase hexadecimal digits expected"))
}

fn closed<T>(
    j: &Json,
    at: &str,
    section: &'static str,
    from_name: fn(&str) -> Option<T>,
) -> Result<T, Refusal> {
    let s = string(j, at, section)?;
    from_name(&s).ok_or_else(|| {
        Refusal::invalid(
            Rule::Lists,
            at,
            format!("{s:?} is not a value of its closed list"),
        )
    })
}

fn unknown_state(state: &str, at: &str) -> Refusal {
    Refusal::invalid(
        Rule::Lists,
        at,
        format!("{state:?} is not a value of its closed list"),
    )
}

/// A measure (§ 2, rule 2): a value without its uncertainty is not one.
fn mesure(j: &Json, at: &str, cx: &Cx) -> Result<Mesure, Refusal> {
    if !matches!(j, Json::Object(_)) {
        return Err(Refusal::invalid(
            Rule::MeasureHasUncertainty,
            at,
            "a value without its uncertainty is not a measure: {\"est\", \"sigma\"} expected",
        ));
    }
    let mut o = Obj::new(j, at, cx, "§ 2")?;
    let est = o.req_real("est")?;
    let Some((s, s_at)) = o.opt("sigma") else {
        return Err(Refusal::invalid(
            Rule::MeasureHasUncertainty,
            &o.path("sigma"),
            "a measure without its sigma",
        ));
    };
    let sigma = real(s, &s_at, "§ 2")?;
    o.finish()?;
    Ok(Mesure { est, sigma })
}

fn axis(j: &Json, at: &str, section: &'static str) -> Result<Axis, Refusal> {
    closed(j, at, section, Axis::from_name)
}

// ---------------------------------------------------------------------------------------- § 1

fn fiche(doc: &Json, cx: &Cx) -> Result<Fiche, Refusal> {
    let mut o = Obj::new(doc, "", cx, "§ 1")?;
    o.req("format")?;
    o.req("format_version")?;
    let (j, at) = o.req("mount")?;
    let mount = mount(j, &at, cx)?;
    let (j, at) = o.req("lineage")?;
    let lineage = lineage(j, &at, cx)?;
    let (j, at) = o.req("axes")?;
    let axes = axes(j, &at, cx)?;
    let (j, at) = o.req("terms")?;
    let terms = items(j, &at, "§ 1", |t, at| term(t, at, cx))?;
    let (j, at) = o.req("prescriptions")?;
    let prescriptions = items(j, &at, "§ 1", |p, at| prescription(p, at, cx))?;
    let (j, at) = o.req("settings")?;
    let settings = items(j, &at, "§ 1", |s, at| setting(s, at, cx))?;
    o.finish()?;
    Ok(Fiche {
        mount,
        lineage,
        axes,
        terms,
        prescriptions,
        settings,
    })
}

// ---------------------------------------------------------------------------------------- § 3

fn mount(j: &Json, at: &str, cx: &Cx) -> Result<Mount, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 3")?;
    let (id_j, id_at) = o.req("id")?;
    let id = MountId::new(&string(id_j, &id_at, "§ 3")?)
        .ok_or_else(|| form("§ 3", &id_at, "a mount id is [a-z0-9-]{1,64}"))?;
    let (f, f_at) = o.req("family")?;
    let family = closed(f, &f_at, "§ 3", Family::from_name)?;
    let variant = match o.opt("variant") {
        Some((v, v_at)) => Some(Variant::from_name(&string(v, &v_at, "§ 3")?)),
        None => None,
    };
    o.finish()?;
    Ok(Mount {
        id,
        family,
        variant,
    })
}

fn lineage(j: &Json, at: &str, cx: &Cx) -> Result<Lineage, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 3")?;

    let (p, p_at) = o.req("parent")?;
    let mut po = Obj::new(p, &p_at, cx, "§ 3")?;
    let parent = match po.tag("state")? {
        (s, _) if s == "none" => Parent::None,
        (s, _) if s == "version" => Parent::Version {
            sha256: po.req_sha("sha256")?,
        },
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    po.finish()?;

    let (a, a_at) = o.req("algorithm")?;
    let mut ao = Obj::new(a, &a_at, cx, "§ 3")?;
    let algorithm = Algorithm {
        software: ao.req_str("software")?,
        version: ao.req_str("version")?,
    };
    ao.finish()?;

    let (r, r_at) = o.req("recordings")?;
    let recordings = items(r, &r_at, "§ 3", |r, at| recording(r, at, cx))?;

    let (d, d_at) = o.req("declaration")?;
    let mut d_o = Obj::new(d, &d_at, cx, "§ 3")?;
    let declaration = match d_o.tag("state")? {
        (s, _) if s == "declared" => Declaration::Declared {
            sha256: d_o.req_sha("sha256")?,
        },
        (s, _) if s == "none" => Declaration::None,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    d_o.finish()?;

    let (b, b_at) = o.req("budget")?;
    let mut bo = Obj::new(b, &b_at, cx, "§ 3")?;
    let (h, h_at) = bo.req("holding")?;
    let mut ho = Obj::new(h, &h_at, cx, "§ 3")?;
    let holding = match ho.tag("state")? {
        (s, _) if s == "given" => Holding::Given {
            rms_rad: ho.req_real("rms_rad")?,
            exposure_s: ho.req_real("exposure_s")?,
        },
        (s, _) if s == "none" => Holding::None,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    ho.finish()?;
    let (pj, pj_at) = bo.req("pointing")?;
    let mut pjo = Obj::new(pj, &pj_at, cx, "§ 3")?;
    let pointing = match pjo.tag("state")? {
        (s, _) if s == "given" => Pointing::Given {
            peak_rad: pjo.req_real("peak_rad")?,
        },
        (s, _) if s == "none" => Pointing::None,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    pjo.finish()?;
    bo.finish()?;

    let (i, i_at) = o.req("imaging")?;
    let mut io = Obj::new(i, &i_at, cx, "§ 3")?;
    let imaging = match io.tag("state")? {
        (s, _) if s == "given" => Imaging::Given {
            scale_rad_per_px: io.req_real("scale_rad_per_px")?,
        },
        (s, _) if s == "none" => Imaging::None,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    io.finish()?;

    o.finish()?;
    Ok(Lineage {
        parent,
        algorithm,
        recordings,
        declaration,
        budget: Budget { holding, pointing },
        imaging,
    })
}

fn recording(j: &Json, at: &str, cx: &Cx) -> Result<Recording, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 3")?;
    let id = o.req_str("id")?;
    let name = o.req_str("name")?;
    let bytes = o.req_unsigned("bytes")?;
    let sha256 = o.req_sha("sha256")?;
    let (u, u_at) = o.req("utc")?;
    let mut uo = Obj::new(u, &u_at, cx, "§ 3")?;
    let utc = match uo.tag("state")? {
        (s, _) if s == "established" => Utc::Established {
            first: uo.req_str("first")?,
            last: uo.req_str("last")?,
        },
        (s, _) if s == "not_established" => Utc::NotEstablished,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    uo.finish()?;
    o.finish()?;
    Ok(Recording {
        id,
        name,
        bytes,
        sha256,
        utc,
    })
}

// ---------------------------------------------------------------------------------------- § 4

fn axes(j: &Json, at: &str, cx: &Cx) -> Result<Axes, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 4")?;
    let (a1, a1_at) = o.req("axis1")?;
    let axis1 = axis_model(a1, &a1_at, cx)?;
    let (a2, a2_at) = o.req("axis2")?;
    let axis2 = axis_model(a2, &a2_at, cx)?;
    o.finish()?;
    Ok(Axes { axis1, axis2 })
}

fn axis_model(j: &Json, at: &str, cx: &Cx) -> Result<AxisModel, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 4")?;
    let (r, r_at) = o.req("role")?;
    let role = closed(r, &r_at, "§ 4", Role::from_name)?;
    let (c, c_at) = o.req("chain")?;
    let mut co = Obj::new(c, &c_at, cx, "§ 4")?;
    let (or, or_at) = co.req("origin")?;
    let origin = closed(or, &or_at, "§ 4", Origin::from_name)?;
    let stages = match co.opt("stages") {
        Some((s, s_at)) => Some(items(s, &s_at, "§ 4", |s, at| stage(s, at, cx))?),
        None => None,
    };
    co.finish()?;
    o.finish()?;
    Ok(AxisModel {
        role,
        chain: Chain { origin, stages },
    })
}

fn stage(j: &Json, at: &str, cx: &Cx) -> Result<Stage, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 4")?;
    let id = o.req_str("id")?;
    let stage_type = StageType::from_name(&o.req_str("type")?);
    let (r, r_at) = o.req("ratio")?;
    let mut ro = Obj::new(r, &r_at, cx, "§ 4")?;
    let ratio = match ro.tag("state")? {
        (s, _) if s == "declared" => StageRatio::Declared {
            value: ro.req_real("value")?,
        },
        (s, _) if s == "identified" => StageRatio::Identified {
            measure: ro.req_mesure("measure", cx)?,
        },
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    ro.finish()?;
    let teeth = match o.opt("teeth") {
        Some((t, t_at)) => {
            let mut to = Obj::new(t, &t_at, cx, "§ 4")?;
            let teeth = Teeth {
                input: to.req_unsigned("input")?,
                output: to.req_unsigned("output")?,
            };
            to.finish()?;
            Some(teeth)
        }
        None => None,
    };
    o.finish()?;
    Ok(Stage {
        id,
        stage_type,
        ratio,
        teeth,
    })
}

// ---------------------------------------------------------------------------------------- § 5

fn term(j: &Json, at: &str, cx: &Cx) -> Result<Term, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.1")?;
    let id = o.req_str("id")?;
    let (a, a_at) = o.req("axis")?;
    let axis = axis(a, &a_at, "§ 5.1")?;
    let kind = Kind::from_name(&o.req_str("kind")?);
    let (d, d_at) = o.req("domain")?;
    let domain = closed(d, &d_at, "§ 5.1", Domain::from_name)?;
    let attachment = match o.opt("attachment") {
        Some((a, a_at)) => Some(attachment(a, &a_at, &kind, cx)?),
        None => None,
    };
    let (s, s_at) = o.req("status")?;
    let status = status(s, &s_at, cx)?;
    // § 2, rule 1, before the numbers are read: under these statuses there are none to read.
    if !status.is_measured()
        && let Some(key) = ["value", "effect", "remaining", "validity"]
            .into_iter()
            .find(|k| o.has(k))
    {
        return Err(Refusal::invalid(
            Rule::NoNumberWhenNotMeasured,
            &o.path(key),
            format!(
                "a term {} has no {key}: not measured is never zero",
                status.name()
            ),
        ));
    }
    let value = match o.opt("value") {
        Some((v, v_at)) => Some(term_value(v, &v_at, &kind, cx)?),
        None => None,
    };
    let effect = match o.opt("effect") {
        Some((e, e_at)) => Some(effect(e, &e_at, cx, false)?),
        None => None,
    };
    let remaining = match o.opt("remaining") {
        Some((r, r_at)) => {
            let mut ro = Obj::new(r, &r_at, cx, "§ 5.3")?;
            let (state, state_at) = ro.tag("state")?;
            let remaining = match state.as_str() {
                "measured" => Remaining::Measured(self::effect(r, &r_at, cx, true)?),
                "not_measured" => {
                    ro.finish()?;
                    Remaining::NotMeasured
                }
                _ => return Err(unknown_state(&state, &state_at)),
            };
            Some(remaining)
        }
        None => None,
    };
    let provenance = match o.opt("provenance") {
        Some((p, p_at)) => Some(provenance(p, &p_at, cx)?),
        None => None,
    };
    let validity = match o.opt("validity") {
        Some((v, v_at)) => Some(validity(v, &v_at, cx)?),
        None => None,
    };
    o.finish()?;
    Ok(Term {
        id,
        axis,
        kind,
        domain,
        attachment,
        status,
        value,
        effect,
        remaining,
        provenance,
        validity,
    })
}

fn attachment(j: &Json, at: &str, kind: &Kind, cx: &Cx) -> Result<Attachment, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.1")?;
    let attachment = match o.tag("state")? {
        (s, _) if s == "attached" => {
            let stage = o.req_str("stage")?;
            // A line's own fields (§ 6.2); any other kind has none, which `finish` says when
            // strict. A term of an unknown kind keeps the line's if it has them.
            let line = if *kind == Kind::Line || (matches!(kind, Kind::Unknown(_)) && o.has("part"))
            {
                Some(LineAttachment {
                    part: Part::from_name(&o.req_str("part")?),
                    harmonic: o.req_unsigned("harmonic")?,
                    expected_k: o.req_real("expected_k")?,
                })
            } else {
                None
            };
            Attachment::Attached { stage, line }
        }
        (s, _) if s == "unattached" => Attachment::Unattached,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    o.finish()?;
    Ok(attachment)
}

fn status(j: &Json, at: &str, cx: &Cx) -> Result<Status, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.2")?;
    let status = match o.tag("state")? {
        (s, _) if s == "compensated" => {
            let (b, b_at) = o.req("by")?;
            let by = match string(b, &b_at, "§ 5.2")?.as_str() {
                "cyclops" => By::Cyclops,
                "board" => By::Board {
                    setting: o.req_str("setting")?,
                },
                "prescription" => By::Prescription {
                    prescription: o.req_str("prescription")?,
                },
                other => return Err(unknown_state(other, &b_at)),
            };
            Status::Compensated(by)
        }
        (s, _) if s == "prescribed" => Status::Prescribed {
            prescription: o.req_str("prescription")?,
        },
        (s, _) if s == "reported" => {
            let (w, w_at) = o.req("why")?;
            Status::Reported {
                why: closed(w, &w_at, "§ 5.2", Why::from_name)?,
            }
        }
        (s, _) if s == "not_identifiable" => {
            let (c, c_at) = o.req("confounded_with")?;
            let confounded_with = items(c, &c_at, "§ 5.2", |c, at| confound(c, at, cx))?;
            let (n, n_at) = o.req("needs")?;
            Status::NotIdentifiable {
                confounded_with,
                needs: items(n, &n_at, "§ 5.2", |n, at| need(n, at, cx))?,
            }
        }
        (s, _) if s == "not_measured" => {
            let (n, n_at) = o.req("needs")?;
            Status::NotMeasured {
                needs: items(n, &n_at, "§ 5.2", |n, at| need(n, at, cx))?,
            }
        }
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    o.finish()?;
    Ok(status)
}

fn confound(j: &Json, at: &str, cx: &Cx) -> Result<Confound, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.2")?;
    let c = match o.tag("kind")? {
        (k, _) if k == "term" => Confound::Term {
            term: o.req_str("term")?,
        },
        (k, _) if k == "effect" => Confound::Effect {
            effect: EffectCode::from_name(&o.req_str("effect")?),
        },
        (k, at) => return Err(unknown_state(&k, &at)),
    };
    o.finish()?;
    Ok(c)
}

fn need(j: &Json, at: &str, cx: &Cx) -> Result<Need, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.2")?;
    let need = match o.tag("kind")?.0.as_str() {
        "sensor" => {
            let (s, s_at) = o.req("sensor")?;
            Need::Sensor {
                sensor: closed(s, &s_at, "§ 5.2", Sensor::from_name)?,
            }
        }
        "protocol" => Need::Protocol {
            protocol: o.req_str("protocol")?,
        },
        "coverage" => {
            let (p, p_at) = o.req("pier_side")?;
            Need::Coverage {
                pier_side: closed(p, &p_at, "§ 5.2", PierSide::from_name)?,
            }
        }
        "sky" => Need::Sky,
        other => {
            // An open list: kept as it is, its fields not read.
            let kind = other.to_owned();
            return Ok(Need::Unknown { kind });
        }
    };
    o.finish()?;
    Ok(need)
}

fn effect(j: &Json, at: &str, cx: &Cx, remaining: bool) -> Result<Effect, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.3")?;
    if remaining {
        o.req("state")?;
    }
    let sky_peak_rad = o.req_real("sky_peak_rad")?;
    let sky_rms_rad = o.req_real("sky_rms_rad")?;
    let (p, p_at) = o.req("pixels")?;
    let mut po = Obj::new(p, &p_at, cx, "§ 5.3")?;
    let pixels = match po.tag("state")? {
        (s, _) if s == "computed" => Pixels::Computed {
            peak: po.req_real("peak")?,
        },
        (s, _) if s == "no_scale" => Pixels::NoScale,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    po.finish()?;
    let (v, v_at) = o.req("verdict")?;
    let mut vo = Obj::new(v, &v_at, cx, "§ 5.3")?;
    let verdict = match vo.tag("state")? {
        (s, _) if s == "judged" => {
            let (b, b_at) = vo.req("budget")?;
            let budget = closed(b, &b_at, "§ 5.3", BudgetKind::from_name)?;
            let (r, r_at) = vo.req("result")?;
            Verdict::Judged {
                budget,
                result: closed(r, &r_at, "§ 5.3", Comparison::from_name)?,
            }
        }
        (s, _) if s == "no_budget" => Verdict::NoBudget,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    vo.finish()?;
    o.finish()?;
    Ok(Effect {
        sky_peak_rad,
        sky_rms_rad,
        pixels,
        verdict,
    })
}

fn provenance(j: &Json, at: &str, cx: &Cx) -> Result<Provenance, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.4")?;
    let (r, r_at) = o.req("recordings")?;
    let recordings = strings(r, &r_at, "§ 5.4")?;
    let protocol = o.req_str("protocol")?;
    let (s, s_at) = o.req("sources")?;
    let sources = items(s, &s_at, "§ 5.4", |s, at| source(s, at, cx))?;
    o.finish()?;
    Ok(Provenance {
        recordings,
        protocol,
        sources,
    })
}

fn source(j: &Json, at: &str, cx: &Cx) -> Result<Source, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.4")?;
    let source = match o.tag("kind")?.0.as_str() {
        "board" => Source::Board,
        "sky" => Source::Sky {
            floor_rad: o.req_real("floor_rad")?,
        },
        "angle_sensor" => Source::AngleSensor {
            floor_rad: o.req_real("floor_rad")?,
        },
        "accelerometer" => Source::Accelerometer {
            floor_m_per_s2: o.req_real("floor_m_per_s2")?,
        },
        "gyro" => Source::Gyro {
            floor_rad_per_s: o.req_real("floor_rad_per_s")?,
        },
        other => {
            let kind = other.to_owned();
            return Ok(Source::Unknown { kind });
        }
    };
    o.finish()?;
    Ok(source)
}

fn validity(j: &Json, at: &str, cx: &Cx) -> Result<Validity, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.5")?;
    let (d, d_at) = o.req("depends_on")?;
    let depends_on = items(d, &d_at, "§ 5.5", |d, at| dependency(d, at, cx))?;
    o.finish()?;
    Ok(Validity { depends_on })
}

fn dependency(j: &Json, at: &str, cx: &Cx) -> Result<Dependency, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.5")?;
    let variable = Variable::from_name(&o.req_str("variable")?);
    let axis = match o.opt("axis") {
        Some((a, a_at)) => Some(axis(a, &a_at, "§ 5.5")?),
        None => None,
    };
    let (m, m_at) = o.req("at_measure")?;
    let at_measure = at_measure(m, &m_at, variable.form(), cx)?;
    o.finish()?;
    Ok(Dependency {
        variable,
        axis,
        at_measure,
    })
}

fn at_measure(j: &Json, at: &str, form: Option<Form>, cx: &Cx) -> Result<AtMeasure, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 5.5")?;
    let m = match o.tag("state")? {
        (s, _) if s == "unknown" => AtMeasure::Unknown,
        (s, _) if s == "known" => {
            let present: Vec<&str> = ["equals", "one_of", "range"]
                .into_iter()
                .filter(|k| o.has(k))
                .collect();
            match present.as_slice() {
                [] => {
                    return Err(Refusal::invalid(
                        Rule::NoDefault,
                        at,
                        "a known value has equals, one_of or range",
                    ));
                }
                [_] => {}
                _ => return Err(form_err(at, "one form only: equals, one_of or range")),
            }
            match form {
                // A form this reader does not read: the variable is unknown to it, or its form is
                // not fixed (`chopper`). Its value is not read; the validation says whether it may
                // be there.
                None => {
                    for k in present {
                        o.opt(k);
                    }
                    AtMeasure::Unread
                }
                Some(form) => {
                    if let Some((v, v_at)) = o.opt("equals") {
                        AtMeasure::Equals(config_value(v, &v_at, form, cx)?)
                    } else if let Some((v, v_at)) = o.opt("one_of") {
                        AtMeasure::OneOf(items(v, &v_at, "§ 5.5", |v, at| {
                            config_value(v, at, form, cx)
                        })?)
                    } else {
                        let (r, r_at) = o.req("range")?;
                        let bounds = reals(r, &r_at, "§ 5.5")?;
                        let [min, max] = bounds[..] else {
                            return Err(form_err(&r_at, "a range is [min, max]"));
                        };
                        AtMeasure::Range { min, max }
                    }
                }
            }
        }
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    o.finish()?;
    Ok(m)
}

fn form_err(at: &str, detail: &str) -> Refusal {
    form("§ 5.5", at, detail)
}

/// A value `V` in the form of its variable or setting (§§ 5.5, 8).
fn config_value(j: &Json, at: &str, form: Form, cx: &Cx) -> Result<ConfigValue, Refusal> {
    const S: &str = "§ 5.5";
    Ok(match form {
        Form::Current => {
            let mut o = Obj::new(j, at, cx, S)?;
            let c = Current {
                low_ma: o.req_unsigned("low_ma")?,
                high_ma: o.req_unsigned("high_ma")?,
            };
            o.finish()?;
            ConfigValue::Current(c)
        }
        Form::Integer => ConfigValue::Integer(unsigned(j, at, S)?),
        Form::Flag => ConfigValue::Flag(boolean(j, at, S)?),
        Form::Text | Form::PhaseTable => ConfigValue::Text(string(j, at, S)?),
        Form::Backlash => {
            let mut o = Obj::new(j, at, cx, S)?;
            let b = BacklashSetting {
                arcsec: o.req_unsigned("arcsec")?,
                rate: o.req_unsigned("rate")?,
            };
            o.finish()?;
            ConfigValue::Backlash(b)
        }
        Form::Driver => {
            let mut o = Obj::new(j, at, cx, S)?;
            let d = Driver {
                axis_driver: o.req_unsigned("axis_driver")?,
                board: o.req_unsigned("board")?,
            };
            o.finish()?;
            ConfigValue::Driver(d)
        }
        Form::Number => ConfigValue::Number(real(j, at, S)?),
    })
}

// ---------------------------------------------------------------------------------------- § 6

fn term_value(j: &Json, at: &str, kind: &Kind, cx: &Cx) -> Result<TermValue, Refusal> {
    let section = match kind {
        Kind::Ratio => "§ 6.1",
        Kind::Line => "§ 6.2",
        Kind::FullStepError => "§ 6.3",
        Kind::Stiffness => "§ 6.4",
        Kind::Backlash => "§ 6.5",
        Kind::Resonance => "§ 6.6",
        Kind::GeometricResidual => "§ 6.7",
        Kind::Unknown(_) => return Ok(TermValue::Unread),
    };
    let mut o = Obj::new(j, at, cx, section)?;
    let value = match kind {
        Kind::Ratio => TermValue::Ratio(RatioValue {
            motor_turns_per_axis_turn: o.req_mesure("motor_turns_per_axis_turn", cx)?,
        }),
        Kind::Line => TermValue::Line(LineValue {
            k: o.req_mesure("k", cx)?,
            amplitude_rad: o.req_mesure("amplitude_rad", cx)?,
            phase_rad: o.req_mesure("phase_rad", cx)?,
            phase_origin: {
                let (p, p_at) = o.req("phase_origin")?;
                phase_origin(p, &p_at, cx)?
            },
            nonrepeatable_rad: match o.opt("nonrepeatable_rad") {
                Some((n, n_at)) => Some(mesure(n, &n_at, cx)?),
                None => None,
            },
        }),
        Kind::FullStepError => {
            let (p, p_at) = o.req("points")?;
            TermValue::FullStepError(FullStepValue {
                points: items(p, &p_at, section, |p, at| {
                    let mut po = Obj::new(p, at, cx, section)?;
                    let (c, c_at) = po.req("current")?;
                    let ConfigValue::Current(current) = config_value(c, &c_at, Form::Current, cx)?
                    else {
                        unreachable!("the form Current gives a current")
                    };
                    let (h, h_at) = po.req("harmonics")?;
                    let harmonics = items(h, &h_at, section, |h, at| {
                        let mut ho = Obj::new(h, at, cx, section)?;
                        let harmonic = Harmonic {
                            k: ho.req_mesure("k", cx)?,
                            amplitude_rad: ho.req_mesure("amplitude_rad", cx)?,
                            phase_rad: ho.req_mesure("phase_rad", cx)?,
                            phase_origin: {
                                let (p, p_at) = ho.req("phase_origin")?;
                                phase_origin(p, &p_at, cx)?
                            },
                        };
                        ho.finish()?;
                        Ok(harmonic)
                    })?;
                    po.finish()?;
                    Ok(FullStepPoint { current, harmonics })
                })?,
            })
        }
        Kind::Stiffness => {
            let mut spring = |key: &str| -> Result<Spring, Refusal> {
                let (s, s_at) = o.req(key)?;
                let mut so = Obj::new(s, &s_at, cx, section)?;
                let spring = Spring {
                    soft_n_m_per_rad: so.req_mesure("soft_n_m_per_rad", cx)?,
                    hard_n_m_per_rad: so.req_mesure("hard_n_m_per_rad", cx)?,
                    hard_threshold_n_m: so.req_mesure("hard_threshold_n_m", cx)?,
                };
                so.finish()?;
                Ok(spring)
            };
            let positive = spring("positive")?;
            let negative = spring("negative")?;
            TermValue::Stiffness(StiffnessValue { positive, negative })
        }
        Kind::Backlash => TermValue::Backlash(BacklashValue {
            lost_motion_rad: o.req_mesure("lost_motion_rad", cx)?,
            hysteresis_rad: o.req_mesure("hysteresis_rad", cx)?,
            signature: Signature::from_name(&o.req_str("signature")?),
        }),
        Kind::Resonance => TermValue::Resonance(ResonanceValue {
            frequency_hz: o.req_mesure("frequency_hz", cx)?,
            damping_ratio: o.req_mesure("damping_ratio", cx)?,
        }),
        Kind::GeometricResidual => {
            let (p, p_at) = o.req("pier_side")?;
            let pier_side = closed(p, &p_at, section, PierSide::from_name)?;
            let (n1, n1_at) = o.req("axis1_nodes_rad")?;
            let axis1_nodes_rad = reals(n1, &n1_at, section)?;
            let (n2, n2_at) = o.req("axis2_nodes_rad")?;
            let axis2_nodes_rad = reals(n2, &n2_at, section)?;
            let (r, r_at) = o.req("residual_rad")?;
            let residual_rad = items(r, &r_at, section, |row, at| {
                items(row, at, section, |m, at| mesure(m, at, cx))
            })?;
            TermValue::GeometricResidual(GeometricValue {
                pier_side,
                axis1_nodes_rad,
                axis2_nodes_rad,
                residual_rad,
            })
        }
        Kind::Unknown(_) => unreachable!("returned above"),
    };
    o.finish()?;
    Ok(value)
}

fn phase_origin(j: &Json, at: &str, cx: &Cx) -> Result<PhaseOrigin, Refusal> {
    let mut o = Obj::new(j, at, cx, "§ 6.2")?;
    let origin = match o.tag("state")? {
        (s, _) if s == "session" => PhaseOrigin::Session {
            recording: o.req_str("recording")?,
        },
        (s, _) if s == "electrical" => PhaseOrigin::Electrical,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    o.finish()?;
    Ok(origin)
}

// ---------------------------------------------------------------------------------------- § 7

fn optional_axis(o: &mut Obj<'_>, section: &'static str) -> Result<Option<Axis>, Refusal> {
    match o.opt("axis") {
        Some((a, a_at)) => Ok(Some(axis(a, &a_at, section)?)),
        None => Ok(None),
    }
}

fn prescription(j: &Json, at: &str, cx: &Cx) -> Result<Prescription, Refusal> {
    const S: &str = "§ 7";
    let mut o = Obj::new(j, at, cx, S)?;
    let id = o.req_str("id")?;
    let axis = optional_axis(&mut o, S)?;

    let (a, a_at) = o.req("action")?;
    let mut ao = Obj::new(a, &a_at, cx, S)?;
    let action = match ao.tag("kind")?.0.as_str() {
        "imbalance_mass" => {
            let mass_kg = ao.req_real("mass_kg")?;
            let arm_m = ao.req_real("arm_m")?;
            let (t, t_at) = ao.req("torque_sign")?;
            let torque_sign = match t {
                Json::Number(text) => json::signed_of(text),
                _ => None,
            }
            .ok_or_else(|| form(S, &t_at, "torque_sign is 1 or -1"))?;
            Action::ImbalanceMass {
                mass_kg,
                arm_m,
                torque_sign,
            }
        }
        "belt_tension" => Action::BeltTension {
            tension_n: ao.req_real("tension_n")?,
        },
        other => Action::Unknown {
            kind: other.to_owned(),
        },
    };
    if !matches!(action, Action::Unknown { .. }) {
        ao.finish()?;
    }

    let (c, c_at) = o.req("cost")?;
    let mut co = Obj::new(c, &c_at, cx, S)?;
    let (t, t_at) = co.req("torque")?;
    let mut to = Obj::new(t, &t_at, cx, S)?;
    let torque = match to.tag("state")? {
        (s, _) if s == "computed" => TorqueCost::Computed {
            n_m: to.req_real("n_m")?,
        },
        (s, _) if s == "not_computed" => TorqueCost::NotComputed,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    to.finish()?;
    let (g, g_at) = co.req("goto_margin")?;
    let mut go = Obj::new(g, &g_at, cx, S)?;
    let goto_margin = match go.tag("state")? {
        (s, _) if s == "measured" => GotoMarginCost::Measured {
            fraction: go.req_real("fraction")?,
        },
        (s, _) if s == "not_measured" => GotoMarginCost::NotMeasured,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    go.finish()?;
    let (w, w_at) = co.req("wear")?;
    let mut wo = Obj::new(w, &w_at, cx, S)?;
    let wear = match wo.tag("state")? {
        (s, _) if s == "assessed" => {
            let (l, l_at) = wo.req("level")?;
            WearCost::Assessed {
                level: closed(l, &l_at, S, WearLevel::from_name)?,
            }
        }
        (s, _) if s == "not_assessed" => WearCost::NotAssessed,
        (s, at) => return Err(unknown_state(&s, &at)),
    };
    wo.finish()?;
    co.finish()?;

    let (ju, ju_at) = o.req("justification")?;
    let mut jo = Obj::new(ju, &ju_at, cx, S)?;
    let (terms, terms_at) = jo.req("terms")?;
    let justification = Justification {
        terms: strings(terms, &terms_at, S)?,
    };
    jo.finish()?;

    let (st, st_at) = o.req("state")?;
    let mut so = Obj::new(st, &st_at, cx, S)?;
    let (s, s_at) = so.req("state")?;
    let state = closed(s, &s_at, S, PrescriptionStep::from_name)?;
    let (h, h_at) = so.req("history")?;
    let history = items(h, &h_at, S, |e, at| {
        history_entry(e, at, cx, S, PrescriptionStep::from_name)
    })?;
    so.finish()?;
    o.finish()?;
    Ok(Prescription {
        id,
        axis,
        action,
        cost: Cost {
            torque,
            goto_margin,
            wear,
        },
        justification,
        state: PrescriptionState { state, history },
    })
}

fn history_entry<S>(
    j: &Json,
    at: &str,
    cx: &Cx,
    section: &'static str,
    from_name: fn(&str) -> Option<S>,
) -> Result<HistoryEntry<S>, Refusal> {
    let mut o = Obj::new(j, at, cx, section)?;
    let (s, s_at) = o.req("state")?;
    let state = closed(s, &s_at, section, from_name)?;
    let (a, a_at) = o.req("at")?;
    let at_ = at_value(a, &a_at, cx, section)?;
    o.finish()?;
    Ok(HistoryEntry { state, at: at_ })
}

fn at_value(j: &Json, at: &str, cx: &Cx, section: &'static str) -> Result<At, Refusal> {
    let mut o = Obj::new(j, at, cx, section)?;
    let value = match o.tag("kind")? {
        (k, _) if k == "this_version" => At::ThisVersion,
        (k, _) if k == "version" => At::Version {
            sha256: o.req_sha("sha256")?,
        },
        (k, _) if k == "recording" => At::Recording {
            recording: o.req_str("recording")?,
        },
        (k, at) => return Err(unknown_state(&k, &at)),
    };
    o.finish()?;
    Ok(value)
}

// ---------------------------------------------------------------------------------------- § 8

fn read_board_value(
    j: &Json,
    at: &str,
    kind: &SettingKind,
    cx: &Cx,
) -> Result<BoardValue, Refusal> {
    match kind.form() {
        Some(form) => Ok(BoardValue::Known(config_value(j, at, form, cx)?)),
        None => Ok(BoardValue::Unread),
    }
}

fn setting(j: &Json, at: &str, cx: &Cx) -> Result<Setting, Refusal> {
    const S: &str = "§ 8";
    let mut o = Obj::new(j, at, cx, S)?;
    let id = o.req_str("id")?;
    let axis = optional_axis(&mut o, S)?;
    let kind = SettingKind::from_name(&o.req_str("kind")?);
    let (b, b_at) = o.req("board_value")?;
    let board_value = read_board_value(b, &b_at, &kind, cx)?;
    let (p, p_at) = o.req("previous")?;
    let previous = read_board_value(p, &p_at, &kind, cx)?;
    let (v, v_at) = o.req("volatile")?;
    let volatile = boolean(v, &v_at, S)?;

    let (ju, ju_at) = o.req("justification")?;
    let mut jo = Obj::new(ju, &ju_at, cx, S)?;
    let (terms, terms_at) = jo.req("terms")?;
    let terms = strings(terms, &terms_at, S)?;
    let (e, e_at) = jo.req("evidence")?;
    let mut eo = Obj::new(e, &e_at, cx, S)?;
    let evidence = match eo.tag("kind")? {
        (k, _) if k == "measured" => {
            let mut one = |prefix: &str| -> Result<(String, &Json, String), Refusal> {
                let found = eo.prefixed(prefix);
                match found.as_slice() {
                    [] => Err(Refusal::invalid(
                        Rule::NoDefault,
                        &join(&e_at, &format!("{prefix}…")),
                        format!("a field {prefix}<unit> is required"),
                    )),
                    [(key, j, _)] => Ok(((*key).to_owned(), *j, join(&e_at, key))),
                    _ => Err(form(S, &e_at, format!("one field {prefix}<unit> only"))),
                }
            };
            let (measured_key, mj, m_at) = one("measured_")?;
            let (resolution_key, rj, r_at) = one("resolution_")?;
            Evidence::Measured {
                measured: mesure(mj, &m_at, cx)?,
                measured_key,
                resolution: real(rj, &r_at, S)?,
                resolution_key,
            }
        }
        (k, _) if k == "compared" => {
            let (c, c_at) = eo.req("candidates")?;
            Evidence::Compared {
                candidates: items(c, &c_at, S, |c, at| {
                    let mut co = Obj::new(c, at, cx, S)?;
                    let (b, b_at) = co.req("board_value")?;
                    let board_value = read_board_value(b, &b_at, &kind, cx)?;
                    let sky_rms_rad = co.req_mesure("sky_rms_rad", cx)?;
                    co.finish()?;
                    Ok(Candidate {
                        board_value,
                        sky_rms_rad,
                    })
                })?,
            }
        }
        (k, at) => return Err(unknown_state(&k, &at)),
    };
    eo.finish()?;
    jo.finish()?;

    let (st, st_at) = o.req("state")?;
    let mut so = Obj::new(st, &st_at, cx, S)?;
    let (s, s_at) = so.req("state")?;
    let state = closed(s, &s_at, S, SettingStep::from_name)?;
    let (h, h_at) = so.req("history")?;
    let history = items(h, &h_at, S, |e, at| {
        history_entry(e, at, cx, S, SettingStep::from_name)
    })?;
    let previous_restored = match so.opt("previous_restored") {
        Some((r, r_at)) => {
            let mut ro = Obj::new(r, &r_at, cx, S)?;
            let restored = match ro.tag("state")? {
                (s, _) if s == "read_back" => {
                    let (a, a_at) = ro.req("at")?;
                    Restored::ReadBack {
                        at: at_value(a, &a_at, cx, S)?,
                    }
                }
                (s, _) if s == "not_read_back" => Restored::NotReadBack,
                (s, at) => return Err(unknown_state(&s, &at)),
            };
            ro.finish()?;
            Some(restored)
        }
        None => None,
    };
    so.finish()?;
    o.finish()?;
    Ok(Setting {
        id,
        axis,
        kind,
        board_value,
        previous,
        volatile,
        justification: SettingJustification { terms, evidence },
        state: SettingState {
            state,
            history,
            previous_restored,
        },
    })
}
