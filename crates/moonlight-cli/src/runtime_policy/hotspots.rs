use std::collections::BTreeMap;

use super::{bundle::Hotspots, LoadedPoint, LoadedRun, Report};

const MAX_DELTAS: usize = 5;

pub(super) fn compare(point: &LoadedPoint<'_>, report: &mut Report) {
    let prefix = format!("point.{}.hotspots", point.scale);
    let anchor = &point.reference[0].bundle.hotspots;
    if point.runs().any(|run| {
        let doc = &run.bundle.hotspots;
        doc.status != "collected" || doc.total_weight == 0
    }) {
        report.record(format!("{prefix}.status"), "insufficient hotspot evidence");
        return;
    }
    if !point
        .runs()
        .all(|run| comparable(anchor, &run.bundle.hotspots))
    {
        report.record(
            format!("{prefix}.status"),
            "incomparable or incomplete hotspot collector semantics",
        );
        return;
    }
    let Some(reference) = common_shares(&point.reference) else {
        report.record(
            format!("{prefix}.status"),
            "invalid hotspot identity or weight",
        );
        return;
    };
    let Some(candidate) = common_shares(&point.candidate) else {
        report.record(
            format!("{prefix}.status"),
            "invalid hotspot identity or weight",
        );
        return;
    };
    let mut ranked = Vec::new();
    for (id, (symbol, candidate_share)) in candidate {
        // The profiler's top list can omit a symbol. Its absence is unknown
        // weight, so report only matched identities.
        if let Some((_, reference_share)) = reference.get(id) {
            let delta = candidate_share - reference_share;
            if delta > 0.0 {
                ranked.push((id, symbol, *reference_share, candidate_share, delta));
            }
        }
    }
    ranked.sort_by(|left, right| right.4.total_cmp(&left.4).then_with(|| left.0.cmp(right.0)));
    report.record(
        format!("{prefix}.status"),
        "compared matching hotspot identities",
    );
    report.record(format!("{prefix}.reported"), ranked.len().min(MAX_DELTAS));
    for (index, (id, symbol, reference, candidate, delta)) in
        ranked.into_iter().take(MAX_DELTAS).enumerate()
    {
        let key = format!("{prefix}.{}", index + 1);
        report.record(format!("{key}.artifact"), "hotspots.json");
        report.record(
            format!("{key}.id"),
            id.chars().take(200).collect::<String>(),
        );
        report.record(
            format!("{key}.symbol"),
            symbol.chars().take(200).collect::<String>(),
        );
        report.record(format!("{key}.reference_share"), reference);
        report.record(format!("{key}.candidate_share"), candidate);
        report.record(format!("{key}.delta_share"), delta);
        report.record(format!("{key}.interpretation"), "bottleneck hypothesis");
    }
}

fn common_shares<'a>(runs: &'a [LoadedRun<'_>]) -> Option<BTreeMap<&'a str, (&'a str, f64)>> {
    let mut combined = BTreeMap::new();
    for (index, run) in runs.iter().enumerate() {
        let document = &run.bundle.hotspots;
        let mut current = BTreeMap::new();
        for hotspot in &document.hotspots {
            if hotspot.id.is_empty()
                || hotspot.weight > document.total_weight
                || Some(hotspot.metric.as_str()) != document.metric.as_deref()
                || Some(hotspot.unit.as_str()) != document.unit.as_deref()
            {
                return None;
            }
            let share = hotspot.weight as f64 / document.total_weight as f64 / runs.len() as f64;
            if current
                .insert(hotspot.id.as_str(), (hotspot.symbol.as_str(), share))
                .is_some()
            {
                return None;
            }
        }
        if index == 0 {
            combined = current;
        } else {
            combined.retain(|id, (_, total)| {
                if let Some((_, share)) = current.get(id) {
                    *total += share;
                    true
                } else {
                    false
                }
            });
        }
    }
    Some(combined)
}

fn comparable(left: &Hotspots, right: &Hotspots) -> bool {
    let fields = [
        (&left.collector, &right.collector),
        (&left.tool_version, &right.tool_version),
        (&left.event, &right.event),
        (&left.metric, &right.metric),
        (&left.unit, &right.unit),
        (&left.symbolization_mode, &right.symbolization_mode),
        (&left.target_toolchain_kind, &right.target_toolchain_kind),
        (
            &left.target_toolchain_fingerprint_schema_version,
            &right.target_toolchain_fingerprint_schema_version,
        ),
        (
            &left.target_toolchain_fingerprint,
            &right.target_toolchain_fingerprint,
        ),
    ];
    fields
        .iter()
        .all(|(left, right)| left == right && left.as_ref().is_some_and(|value| !value.is_empty()))
        && left.sample_period == right.sample_period
        && left.sample_period.is_some_and(|period| period > 0)
}
