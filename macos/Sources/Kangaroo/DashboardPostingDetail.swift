import SwiftUI

struct DashboardPostingDetail: View {
    @ObservedObject var model: AppModel
    let detail: PostingDetail
    let close: () -> Void
    private var palette = WorkspacePalette()
    @State private var selectedTab = DetailTab.posting
    @State private var locationsExpanded = false

    private enum DetailTab: String, CaseIterable {
        case posting = "Posting"
        case brief = "Fit Brief"
    }

    private var row: PostingRow { detail.row }
    private var locationHeading: String? { row.normalizedLocationText ?? row.location }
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
        if detail.levelIi { flags.append("Level II title") }
        if detail.requiresUsWorkAuth { flags.append("US work authorization") }
        if detail.belowCompFloor { flags.append("Below pay floor") }
        return flags
    }
    private var listingURL: URL? {
        guard let rawURL = row.url, let url = URL(string: rawURL), let scheme = url.scheme?.lowercased(),
              ["http", "https"].contains(scheme), url.host != nil else { return nil }
        return url
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                Picker("Detail view", selection: $selectedTab) {
                    ForEach(DetailTab.allCases, id: \.self) { tab in
                        Text(tab.rawValue).tag(tab)
                    }
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                .fixedSize()
                Spacer(minLength: 0)
                PostingPaneCloseButton(close: close)
            }
            .controlSize(.small)
            .padding(.horizontal, 14)
            .frame(height: 33)
            .background(palette.recessed)
            WorkspaceRule()
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    header
                    WorkspaceRule()
                    if selectedTab == .posting { postingContent } else { briefContent }
                }
                .font(.callout)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.vertical, 18)
            }
            .id(selectedTab)
            WorkspaceRule()
            applicationActions
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Posting details")
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(row.title)
                .font(WorkspaceType.detailTitle)
                .accessibilityAddTraits(.isHeader)
                .fixedSize(horizontal: false, vertical: true)
            if !row.company.isEmpty {
                Text(row.company).font(.callout.weight(.medium))
            }
            if let locationHeading {
                if row.normalizedLocation?.multiple == true || (row.normalizedLocation?.reportedCount ?? 0) > 1 || (row.normalizedLocation?.alternatives?.count ?? 0) > 1 {
                    DisclosureGroup(isExpanded: $locationsExpanded) {
                        if let location = row.normalizedLocation {
                            let alternatives = location.alternatives ?? []
                            ForEach(Array(alternatives.enumerated()), id: \.offset) { _, alternative in
                                Text(alternative.label)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                            let omitted = max(0, (location.reportedCount ?? 0) - alternatives.count)
                            if omitted > 0 {
                                Text(omitted == 1 ? "1 location not identified by the source" : "\(omitted) locations not identified by the source")
                                    .foregroundStyle(.secondary)
                            } else if alternatives.isEmpty {
                                Text("The source did not identify individual locations.")
                                    .foregroundStyle(.secondary)
                            }
                        }
                    } label: { Text(locationHeading) }
                    .foregroundStyle(palette.muted)
                } else {
                    Text(locationHeading).foregroundStyle(palette.muted)
                        .help(row.locationTooltip ?? locationHeading)
                }
            }
            if let salary = nonempty(detail.salaryRaw) { Text(salary) }
            if row.posted != nil || row.expiresOn != nil {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 12) { dates }.fixedSize(horizontal: true, vertical: false)
                    VStack(alignment: .leading, spacing: 4) { dates }
                }
                .font(WorkspaceType.metadata)
                .foregroundStyle(palette.muted)
            }
            if row.appliedAt != nil {
                Label("Applied", systemImage: "checkmark.circle")
                    .font(.caption.weight(.medium)).foregroundStyle(palette.accent)
                    .padding(.horizontal, 7).padding(.vertical, 3)
                    .background(palette.selection, in: RoundedRectangle(cornerRadius: 4))
            }
        }
    }

    @ViewBuilder private var dates: some View {
        if let posted = row.posted { Text("Posted \(dashboardPostingDate(posted))") }
        if let deadline = row.expiresOn { Text("Deadline \(dashboardPostingDate(deadline))") }
    }

    private var postingContent: some View {
        VStack(alignment: .leading, spacing: 20) {
            if let summary = detail.summary, hasContent(summary) {
                bulletSection("Required qualifications", summary.requiredQualifications)
                bulletSection("Responsibilities", summary.responsibilities)
                bulletSection("Nice to have", summary.preferredQualifications)
                bulletSection("Work conditions", summary.workConditions)
            } else {
                Text(listingURL == nil
                     ? "A posting summary is unavailable."
                     : "A posting summary is unavailable. Open the posting for details.")
                    .foregroundStyle(.secondary)
            }
            DisclosureGroup("Listing details") {
                factRows([
                    ("Listed location", row.location),
                    ("Source", row.source),
                    ("Board", row.ats),
                    ("Description source", detail.descriptionSource),
                ])
                .padding(.top, 8)
            }
        }
    }

    private var briefContent: some View {
        VStack(alignment: .leading, spacing: 16) {
            briefButton
            if let brief = detail.brief {
                DashboardBrief(brief: brief, flags: flags)
            } else {
                Text("Generate a fit brief to review evidence and résumé suggestions.")
                    .foregroundStyle(.secondary)
            }
            if detail.brief == nil && !flags.isEmpty {
                bulletSection("Screening flags", flags)
                Text("These flags come from the app’s screening rules.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            DisclosureGroup("Match details") {
                factRows([
                    ("Location tier", tierLabel),
                    ("Keyword score", row.score.map { String($0) }),
                    ("Keywords", keywordList(detail.keywords)),
                    ("Skills held", keywordList(detail.skillsHave)),
                    ("Skills gap", keywordList(detail.skillsGap)),
                ])
                .padding(.top, 8)
            }
        }
    }

    private var applicationActions: some View {
        HStack(spacing: 8) {
            Button(row.appliedAt == nil ? "Mark Applied" : "Undo Applied",
                   systemImage: row.appliedAt == nil ? "checkmark.circle" : "arrow.uturn.backward") {
                if row.appliedAt == nil { model.apply(row.id) } else { model.unapply(row.id) }
            }
            .buttonStyle(.bordered).fixedSize().disabled(!isConnected)
            .help(row.appliedAt == nil ? "Record that you applied on the employer’s site." : "Remove the applied mark.")
            Spacer(minLength: 0)
            if let listingURL {
                Link(destination: listingURL) { Label("Open Posting", systemImage: "arrow.up.right") }
                    .buttonStyle(.borderedProminent).tint(palette.action).fixedSize()
            }
        }
        .controlSize(.small)
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(palette.surface)
    }

    private var briefButton: some View {
        let writing = row.briefStatus == "running"
        let label = writing ? "Writing…" : row.briefStatus == "ok" ? "Rewrite Brief" : row.briefStatus == "failed" ? "Retry Brief" : "Generate Brief"
        return Button(label) { model.makeBrief(row.id) }
            .fixedSize().controlSize(.small)
            .disabled(writing || !isConnected || model.snapshot?.briefsEnabled != true)
    }

    @ViewBuilder private func bulletSection(_ title: String, _ values: [String]) -> some View {
        let items = values.compactMap { nonempty($0) }
        if !items.isEmpty {
            VStack(alignment: .leading, spacing: 7) {
                Text(title).font(.callout.weight(.semibold)).accessibilityAddTraits(.isHeader)
                ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text("•").foregroundStyle(palette.muted).accessibilityHidden(true)
                        Text(item).lineSpacing(2).frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
        }
    }

    private func hasContent(_ summary: PostingSummary) -> Bool {
        (summary.requiredQualifications + summary.responsibilities + summary.preferredQualifications + summary.workConditions)
            .contains { nonempty($0) != nil }
    }
    private func nonempty(_ value: String?) -> String? {
        guard let value = value?.trimmingCharacters(in: .whitespacesAndNewlines), !value.isEmpty else { return nil }
        return value
    }
    private func keywordList(_ values: [String]) -> String? { values.isEmpty ? nil : values.joined(separator: ", ") }

    private func factRows(_ entries: [(String, String?)]) -> some View {
        let values = entries.compactMap { label, value in nonempty(value).map { (label, $0) } }
        return Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 6) {
            ForEach(values, id: \.0) { label, value in
                GridRow(alignment: .firstTextBaseline) {
                    Text(label).foregroundStyle(palette.muted).fixedSize(horizontal: true, vertical: false)
                    Text(value).frame(maxWidth: .infinity, alignment: .leading)
                }
                .accessibilityElement(children: .combine)
            }
        }.font(.callout)
    }
}

struct PostingPaneCloseButton: View {
    let close: () -> Void

    var body: some View {
        Button("Close Posting Details", systemImage: "xmark", action: close)
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .keyboardShortcut(.escape, modifiers: [])
            .help("Close Posting Details (Esc)")
    }
}

private struct DashboardBrief: View {
    let brief: BriefDetail
    let flags: [String]
    private var palette = WorkspacePalette()

    private var payload: JSONValue { brief.payload }
    private var tailoring: JSONValue? { payload["tailoring"] }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(status)
                .font(WorkspaceType.metadata)
                .foregroundStyle(palette.muted)
            if let verdict = string(payload["verdict"]) { Text(verdict).fontWeight(.medium) }
            let skills = strings(payload["key_skills"])
            if !skills.isEmpty { LabeledContent("Key skills", value: skills.joined(separator: ", ")) }
            let missing = strings(tailoring?["missing"])
            if !missing.isEmpty {
                detailBlock("Gaps", value: missing.map { "• \($0)" }.joined(separator: "\n"))
            }
            if !flags.isEmpty {
                detailBlock("Screening flags", value: flags.map { "• \($0)" }.joined(separator: "\n"))
                Text("These flags come from the app’s screening rules.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            if let lead = string(tailoring?["lead_with"]) {
                detailBlock("Lead With", value: lead)
            }
            edits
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
