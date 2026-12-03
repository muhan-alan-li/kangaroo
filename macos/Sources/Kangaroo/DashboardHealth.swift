import SwiftUI

struct DashboardHealthView: View {
    @ObservedObject var model: AppModel
    private var palette = WorkspacePalette()

    private var scanError: String? {
        if case .error(let error) = model.scanState { return error }
        return model.message
    }

    var body: some View {
        if let snapshot = model.snapshot {
            VStack(alignment: .leading, spacing: 16) {
                WorkspaceTitle(title: "Health")
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        healthSection("Scan") {
                            healthRow("Status") { scanStatus }
                            if let scan = snapshot.lastScan {
                                healthRow("Last Scan") {
                                    Text("\(scan.mode.capitalized) · \(scanResult(scan.status)) · \(dashboardTimestamp(scan.finishedAt ?? scan.startedAt))")
                                }
                            } else {
                                healthRow("Last Scan") { Text("No scan has run") }
                            }
                            healthRow("Next Scheduled Scan") {
                                TimelineView(.periodic(from: .now, by: 60)) { context in
                                    if let next = nextSlot(after: context.date) {
                                        Text(next.formatted(.dateTime.weekday(.abbreviated).month(.abbreviated).day().hour().minute()))
                                    }
                                }
                            }
                            if let scanError {
                                healthRow("Last Message") { Text(scanError) }
                            }
                        }

                        VStack(alignment: .leading, spacing: 0) {
                            sectionHeader("Boards")
                            HStack(spacing: 0) {
                                metric("Working", snapshot.boardOk)
                                WorkspaceRule(vertical: true)
                                metric("Failing", snapshot.boardFailing)
                                WorkspaceRule(vertical: true)
                                metric("Broken", snapshot.boardBroken)
                                WorkspaceRule(vertical: true)
                                metric("Total", snapshot.boardTotal)
                            }
                            .fixedSize(horizontal: false, vertical: true)
                        }
                        .modifier(WorkspacePanel())

                        healthSection("Postings") {
                            count("Live", snapshot.livePostings)
                            count("Seen", snapshot.seenCount)
                            healthRow("Briefs") { Text(snapshot.briefsEnabled ? "Enabled" : "Disabled") }
                        }
                        healthSection("Data") {
                            healthRow("Database") {
                                Text(snapshot.hasDatabase ? snapshot.databasePath : "Unavailable")
                            }
                            count("Configuration Files", snapshot.configFiles)
                        }
                    }
                    .padding(.bottom, 2)
                    .textSelection(.enabled)
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 22)
            .padding(.bottom, 16)
            .frame(maxWidth: 808)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }

    @ViewBuilder private var scanStatus: some View {
        switch model.scanState {
        case .idle:
            Label("Idle", systemImage: "circle")
                .foregroundStyle(palette.muted)
        case .running(let mode):
            HStack(spacing: 6) {
                ProgressView().controlSize(.small).accessibilityHidden(true)
                Text("Scanning (\(mode.lowercased()))")
            }
        case .error:
            Label("Failed", systemImage: "exclamationmark.circle")
                .foregroundStyle(.red)
        }
    }

    private func healthSection<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            sectionHeader(title)
            Grid(alignment: .leading, horizontalSpacing: 22, verticalSpacing: 11, content: content)
                .font(.callout)
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .modifier(WorkspacePanel())
    }

    private func healthRow<Content: View>(_ label: String, @ViewBuilder value: () -> Content) -> some View {
        GridRow(alignment: .firstTextBaseline) {
            Text(label).foregroundStyle(palette.muted)
            value().frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }

    private func sectionHeader(_ title: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title)
                .font(.callout.weight(.semibold))
                .accessibilityAddTraits(.isHeader)
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(palette.recessed)
            WorkspaceRule()
        }
    }

    private func metric<T: BinaryInteger>(_ title: String, _ value: T) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(title)
                .font(.caption)
                .foregroundStyle(palette.muted)
            Text(Int64(value), format: .number)
                .font(.system(.title2, design: .monospaced).weight(.medium))
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private func count<T: BinaryInteger>(_ title: String, _ value: T) -> some View {
        healthRow(title) {
            Text(Int64(value), format: .number).font(WorkspaceType.metadata)
        }
    }

    private func scanResult(_ status: String) -> String {
        status == "ok" ? "Completed" : status.capitalized
    }

    private func nextSlot(after date: Date, calendar: Calendar = .current) -> Date? {
        (2...6).flatMap { weekday in
            [9, 13, 17].compactMap { hour in
                calendar.nextDate(after: date, matching: DateComponents(hour: hour, minute: 0, second: 0, weekday: weekday),
                                  matchingPolicy: .nextTime)
            }
        }.min()
    }
}
