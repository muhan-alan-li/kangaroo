import SwiftUI

struct DashboardPostingDetail: View {
    @ObservedObject var model: AppModel
    let detail: PostingDetail

    private var row: PostingRow { detail.row }

    private var isConnected: Bool {
        if case .connected = model.connection { return true }
        return false
    }

    private var tierLabel: String? {
        guard let key = row.tier else { return nil }
        return model.snapshot?.tiers.first { $0.key == key }?.label ?? key
    }

    private var flags: [String] {
        var flags: [String] = []
        if detail.levelIi { flags.append("Level II") }
        if detail.requiresUsWorkAuth { flags.append("US work authorization") }
        if detail.belowCompFloor { flags.append("Below pay floor") }
        return flags
    }

    private var listingURL: URL? {
        guard let rawURL = row.url, let url = URL(string: rawURL), let scheme = url.scheme?.lowercased(),
              ["http", "https"].contains(scheme), url.host != nil
        else { return nil }
        return url
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    header
                    if let brief = detail.brief {
                        Divider()
                        DashboardBrief(brief: brief)
                    }
                    facts("Match Details", [
                        ("Location tier", tierLabel),
                        ("Fit score", row.score.map { String($0) }),
                        ("Salary", detail.salaryRaw),
                        ("Keywords", keywordList(detail.keywords)),
                        ("Skills held", keywordList(detail.skillsHave)),
                        ("Skills gap", keywordList(detail.skillsGap)),
                        ("Emails", keywordList(detail.emails)),
                        ("Flags", keywordList(flags)),
                        ("Applied", row.appliedAt.map { dashboardTimestamp($0) }),
                        ("First seen", detail.firstSeenAt.map { dashboardTimestamp($0) }),
                        ("Last seen", detail.lastSeenAt.map { dashboardTimestamp($0) }),
                    ])
                    facts("Listing", [
                        ("Source", row.source),
                        ("Board", row.ats),
                        ("Posted", row.posted.map { dashboardPostingDate($0) }),
                        ("Expires", row.expiresOn.map { dashboardPostingDate($0) }),
                    ])
                    if let description = detail.description?.trimmingCharacters(in: .whitespacesAndNewlines),
                       !description.isEmpty {
                        Divider()
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Description").font(.headline).accessibilityAddTraits(.isHeader)
                            Text(description.prefix(6_000))
                            if description.count > 6_000 {
                                Text("… the rest of the posting is not shown.")
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(16)
            }
            Divider()
            applicationActions
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Posting details")
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(row.title)
                .font(.title2.weight(.semibold))
                .accessibilityAddTraits(.isHeader)
            Text([row.company, row.normalizedLocationText ?? row.location].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · "))
                .foregroundStyle(.secondary)
            if row.appliedAt != nil {
                Label("Applied", systemImage: "checkmark.circle")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            briefButton
                .padding(.top, 3)
        }
    }

    private var applyButton: some View {
        Button(row.appliedAt == nil ? "Mark Applied" : "Undo Applied",
               systemImage: row.appliedAt == nil ? "checkmark.circle" : "arrow.uturn.backward") {
            if row.appliedAt == nil { model.apply(row.id) }
            else { model.unapply(row.id) }
        }
        .fixedSize()
        .disabled(!isConnected)
        .help(row.appliedAt == nil ? "Record that you applied on the employer’s site." : "Remove the applied mark.")
    }

    private var applicationActions: some View {
        HStack(spacing: 8) {
            applyButton
            Spacer(minLength: 0)
            if let listingURL {
                Link(destination: listingURL) {
                    Label("Open Posting", systemImage: "arrow.up.right")
                }
                .buttonStyle(.borderedProminent)
                .fixedSize()
            }
        }
        .controlSize(.small)
        .padding(12)
    }

    private var briefButton: some View {
        let writing = row.briefStatus == "running"
        return Button(writing ? "Writing…" : row.briefStatus == "ok" ? "Rewrite Brief" : "Generate Brief") {
            model.makeBrief(row.id)
        }
        .fixedSize()
        .controlSize(.small)
        .disabled(writing || !isConnected || model.snapshot?.briefsEnabled != true)
    }

    @ViewBuilder
    private func facts(_ title: String, _ entries: [(String, String?)]) -> some View {
        let values = entries.compactMap { label, value in
            value.flatMap { $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : (label, $0) }
        }
        if !values.isEmpty {
            Divider()
            VStack(alignment: .leading, spacing: 8) {
                Text(title).font(.headline).accessibilityAddTraits(.isHeader)
                Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 6) {
                    ForEach(values, id: \.0) { label, value in
                        GridRow(alignment: .firstTextBaseline) {
                            Text(label).foregroundStyle(.secondary).fixedSize(horizontal: true, vertical: false)
                            Text(value).frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        }
    }

    private func keywordList(_ values: [String]) -> String? {
        values.isEmpty ? nil : values.joined(separator: ", ")
    }
}

private struct DashboardBrief: View {
    let brief: BriefDetail

    private var payload: JSONValue { brief.payload }
    private var tailoring: JSONValue? { payload["tailoring"] }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                Label("Fit Brief", systemImage: "bookmark")
                    .font(.headline)
                    .accessibilityAddTraits(.isHeader)
                Spacer()
                Text(status)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            if let verdict = string(payload["verdict"]) { Text(verdict).fontWeight(.medium) }
            let skills = strings(payload["key_skills"])
            if !skills.isEmpty { LabeledContent("Key skills", value: skills.joined(separator: ", ")) }
            if let lead = string(tailoring?["lead_with"]) {
                detailBlock("Lead With", value: lead)
            }
            edits
            let missing = strings(tailoring?["missing"])
            if !missing.isEmpty {
                detailBlock("Gaps", value: missing.map { "• \($0)" }.joined(separator: "\n"))
            }
            if let notes = string(tailoring?["notes"]) {
                detailBlock("Notes", value: notes)
            }
            let dropped = payload["reword_dropped"]?.arrayValue?.count ?? 0
            if dropped > 0 {
                Text("\(dropped) edits omitted because the original wording wasn’t in the résumé.")
                    .font(.callout)
                    .foregroundStyle(.secondary)
            }
            let flags = strings(payload["reword_flags"])
            if !flags.isEmpty { detailBlock("Unverified Terms", value: flags.joined(separator: ", ")) }
            if let error = brief.error { Text(error).foregroundStyle(.red) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var status: String {
        let label: String
        switch brief.status {
        case "ok": label = "Ready"
        case "failed": label = "Failed"
        case "running": label = "Writing"
        default: label = brief.status.capitalized
        }
        return [label, brief.generatedAt.map { dashboardTimestamp($0) }].compactMap { $0 }.joined(separator: " · ")
    }

    @ViewBuilder private var edits: some View {
        if let edits = tailoring?["reword"]?.arrayValue {
            ForEach(Array(edits.enumerated()), id: \.offset) { _, edit in
                if let after = string(edit["after"]) {
                    let heading = [string(edit["req"]), string(edit["where"])].compactMap { $0 }.joined(separator: " · ")
                    detailBlock(heading.isEmpty ? "Résumé Edit" : heading, value: after)
                }
            }
        }
    }

    private func detailBlock(_ heading: String, value: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(heading).font(.callout.weight(.semibold))
            Text(value)
        }
    }

    private func string(_ value: JSONValue?) -> String? {
        guard let string = value?.stringValue?.trimmingCharacters(in: .whitespacesAndNewlines),
              !string.isEmpty
        else { return nil }
        return string
    }

    private func strings(_ value: JSONValue?) -> [String] {
        value?.arrayValue?.compactMap { string($0) } ?? []
    }
}
