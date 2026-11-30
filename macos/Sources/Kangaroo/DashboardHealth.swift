import SwiftUI

struct DashboardHealthView: View {
    @ObservedObject var model: AppModel

    private var scanError: String? {
        if case .error(let error) = model.scanState { return error }
        return model.message
    }

    var body: some View {
        if let snapshot = model.snapshot {
            Form {
                Section("Scan") {
                    LabeledContent("Status") {
                        switch model.scanState {
                        case .idle:
                            Text("Idle")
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
                    if let scan = snapshot.lastScan {
                        LabeledContent("Last Scan",
                                       value: "\(scan.mode.capitalized) · \(scanResult(scan.status)) · \(dashboardTimestamp(scan.finishedAt ?? scan.startedAt))")
                    } else {
                        LabeledContent("Last Scan", value: "No scan has run")
                    }
                    TimelineView(.periodic(from: .now, by: 60)) { context in
                        LabeledContent("Next Scheduled Scan") {
                            if let next = nextSlot(after: context.date) {
                                Text(next.formatted(.dateTime.weekday(.abbreviated).month(.abbreviated).day().hour().minute()))
                            }
                        }
                    }
                    if let scanError {
                        LabeledContent("Last Message", value: scanError)
                    }
                }
                Section("Boards") {
                    count("Working", snapshot.boardOk)
                    count("Failing", snapshot.boardFailing)
                    count("Broken", snapshot.boardBroken)
                    count("Total", snapshot.boardTotal)
                }
                Section("Postings") {
                    count("Live", snapshot.livePostings)
                    count("Seen", snapshot.seenCount)
                    LabeledContent("Briefs", value: snapshot.briefsEnabled ? "Enabled" : "Disabled")
                }
                Section("Data") {
                    LabeledContent("Database") {
                        Text(snapshot.hasDatabase ? snapshot.databasePath : "Unavailable")
                            .multilineTextAlignment(.trailing)
                    }
                    count("Configuration Files", snapshot.configFiles)
                }
            }
            .formStyle(.grouped)
            .frame(maxWidth: 720)
            .frame(maxWidth: .infinity)
            .textSelection(.enabled)
        }
    }

    private func count<T: BinaryInteger>(_ title: String, _ value: T) -> some View {
        LabeledContent(title) {
            Text(Int64(value), format: .number).monospacedDigit()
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
