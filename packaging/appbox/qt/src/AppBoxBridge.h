#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>
#include <functional>

// Asynchronous Qt 6 bridge connecting Lottus AppBox QML to `/usr/bin/lottus-store-backend`.
// Security: NEVER runs as root, NEVER uses shell strings — strictly `QProcess::start(program, argv)`.
class AppBoxBridge : public QObject {
    Q_OBJECT

    Q_PROPERTY(QVariantList apps READ apps NOTIFY stateChanged)
    Q_PROPERTY(bool fuseAvailable READ fuseAvailable NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY stateChanged)
    Q_PROPERTY(bool inspecting READ inspecting NOTIFY stateChanged)
    Q_PROPERTY(bool hasPendingInstall READ hasPendingInstall NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap pendingInspection READ pendingInspection NOTIFY stateChanged)
    Q_PROPERTY(int pendingQueueCount READ pendingQueueCount NOTIFY stateChanged)
    Q_PROPERTY(QString statusBanner READ statusBanner NOTIFY stateChanged)
    Q_PROPERTY(bool statusError READ statusError NOTIFY stateChanged)

    Q_PROPERTY(bool harmonizerOpen READ harmonizerOpen NOTIFY harmonizerChanged)
    Q_PROPERTY(bool harmonizerBusy READ harmonizerBusy NOTIFY harmonizerChanged)
    Q_PROPERTY(QVariantMap harmonizerTarget READ harmonizerTarget NOTIFY harmonizerChanged)

public:
    explicit AppBoxBridge(QObject *parent = nullptr);
    ~AppBoxBridge() override = default;

    QVariantList apps() const { return m_apps; }
    bool fuseAvailable() const { return m_fuseAvailable; }
    bool busy() const { return m_busy; }
    bool inspecting() const { return m_inspecting; }
    bool hasPendingInstall() const { return m_hasPendingInstall; }
    QVariantMap pendingInspection() const { return m_pendingInspection; }
    int pendingQueueCount() const { return m_pendingQueue.size(); }
    QString statusBanner() const { return m_statusBanner; }
    bool statusError() const { return m_statusError; }

    bool harmonizerOpen() const { return m_harmonizerOpen; }
    bool harmonizerBusy() const { return m_harmonizerBusy; }
    QVariantMap harmonizerTarget() const { return m_harmonizerTarget; }

    Q_INVOKABLE void loadApps();
    Q_INVOKABLE void inspectFile(const QString &pathOrUrl);
    Q_INVOKABLE void inspectFiles(const QVariantList &urls);
    Q_INVOKABLE void cancelPending();
    Q_INVOKABLE void installPending(bool moveFile, bool extractAndRun);
    Q_INVOKABLE void launchApp(const QString &id);
    Q_INVOKABLE void removeApp(const QString &id);

    Q_INVOKABLE void openHarmonizerForApp(const QString &desktopId, const QString &appName);
    Q_INVOKABLE void closeHarmonizer();
    Q_INVOKABLE void applyHarmonizer(
        const QString &desktopId,
        const QString &backend,
        const QString &scale,
        const QString &appearance);
    Q_INVOKABLE void resetHarmonizer(const QString &desktopId);

signals:
    void stateChanged();
    void harmonizerChanged();

private:
    QString resolveBackendPath() const;
    QString normalizeLocalPath(const QString &pathOrUrl) const;
    void runJsonQuery(const QStringList &args, const std::function<void(const QByteArray &, bool)> &onDone);
    void inspectNextInQueue();

    QString m_backendPath;
    QVariantList m_apps;
    bool m_fuseAvailable = true;
    bool m_busy = false;
    bool m_inspecting = false;
    bool m_hasPendingInstall = false;
    QVariantMap m_pendingInspection;
    QStringList m_pendingQueue;
    QString m_statusBanner = QStringLiteral("Arraste um arquivo .AppImage aqui ou clique em Selecionar para instalar sem root.");
    bool m_statusError = false;

    bool m_harmonizerOpen = false;
    bool m_harmonizerBusy = false;
    QVariantMap m_harmonizerTarget;
};
