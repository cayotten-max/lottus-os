import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Bazaar + Big Sur Purple application card (real cached/AppStream icon, ODRS rating, zero fake chrome)
Rectangle {
    id: card

    required property var appData
    required property var storeBridge
    property bool compact: false

    radius: 14
    color: hoverArea.hovered
        ? (liquidGlassEnabled ? "#CC1B1330" : "#1B1330")
        : (liquidGlassEnabled ? "#B5130D21" : "#130D21")
    border.color: hoverArea.hovered
        ? "#8B5CF6"
        : (appData.aur_warning ? "#92400E" : (liquidGlassEnabled ? "#3D8B5CF6" : "#2A1E47"))
    border.width: 1
    implicitHeight: compact ? 138 : 154

    Behavior on color { ColorAnimation { duration: 120 } }
    Behavior on border.color { ColorAnimation { duration: 120 } }

    HoverHandler { id: hoverArea }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: card.storeBridge.openAppDetail(card.appData)
    }

    readonly property string activeSource: appData.installed && appData.installed_source
        ? appData.installed_source
        : (appData.primary_source || "flatpak")

    readonly property string actionId: activeSource === "flatpak"
        ? (appData.flatpak_id || appData.pacman_pkg || appData.id)
        : (activeSource === "aur"
            ? (appData.aur_pkg || appData.id)
            : (appData.pacman_pkg || appData.flatpak_id || appData.id))

    function badgeColor(badge) {
        if (badge === "Flatpak") return "#3B2870"
        if (badge === "CachyOS") return "#1D4D4F"
        if (badge === "AUR") return "#78350F"
        if (badge === "Lottus") return "#581C87"
        return "#1E3A5F"
    }

    function badgeTextColor(badge) {
        if (badge === "Flatpak") return "#DDD6FE"
        if (badge === "CachyOS") return "#99F6E4"
        if (badge === "AUR") return "#FDE68A"
        if (badge === "Lottus") return "#F3E8FF"
        return "#BAE6FD"
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            // Real AppStream / Theme / Cached Icon with graceful purple gradient monogram fallback
            Rectangle {
                width: 48
                height: 48
                radius: 12
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "#2A1B4D" }
                    GradientStop { position: 1.0; color: "#1A1130" }
                }
                border.color: "#3F2B6B"
                border.width: 1

                Image {
                    id: iconImg
                    anchors.fill: parent
                    anchors.margins: 5
                    source: card.appData.icon_path || ""
                    asynchronous: true
                    cache: true
                    mipmap: true
                    fillMode: Image.PreserveAspectFit
                    visible: status === Image.Ready
                }

                Text {
                    anchors.centerIn: parent
                    visible: iconImg.status !== Image.Ready
                    text: (card.appData.name || "A").slice(0, 1).toUpperCase()
                    color: "#DDD6FE"
                    font.pixelSize: 19
                    font.bold: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: card.appData.name || ""
                        color: "#F5F0FF"
                        font.pixelSize: 14
                        font.bold: true
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Rectangle {
                        radius: 6
                        color: card.badgeColor(card.appData.source_badge || "Flatpak")
                        implicitWidth: badgeLabel.implicitWidth + 12
                        implicitHeight: 20

                        Text {
                            id: badgeLabel
                            anchors.centerIn: parent
                            text: card.appData.source_badge || "Flatpak"
                            color: card.badgeTextColor(card.appData.source_badge || "Flatpak")
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: card.appData.developer || ""
                        color: "#9B8AC4"
                        font.pixelSize: 11
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    // Real ODRS Rating (or discrete "Sem avaliações" — ZERO fake stars)
                    Text {
                        text: card.appData.rating_label || "Sem avaliações"
                        color: (card.appData.rating_count && card.appData.rating_count > 0) ? "#FBBF24" : "#77689E"
                        font.pixelSize: 10
                        font.bold: Boolean(card.appData.rating_count && card.appData.rating_count > 0)
                    }
                }
            }
        }

        Text {
            text: card.appData.summary || "Clique para ver detalhes completos e permissões."
            color: "#D4C8EE"
            font.pixelSize: 12
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
            Layout.fillWidth: true
            Layout.fillHeight: true
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                visible: Boolean(card.appData.permissions_summary)
                text: card.appData.permissions_summary || ""
                color: "#A78BFA"
                font.pixelSize: 10
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                visible: !card.appData.permissions_summary
                text: card.appData.aur_warning
                    ? "AUR (Comunidade • Somente consulta)"
                    : (card.appData.installs_last_month && card.appData.installs_last_month > 0
                        ? (card.appData.installs_last_month + " inst./mês • Ver detalhes")
                        : "Clique para detalhes")
                color: card.appData.aur_warning ? "#FBBF24" : "#7E6DA8"
                font.pixelSize: 10
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Button {
                visible: !!card.appData.installed
                text: "Abrir"
                enabled: !card.storeBridge.busy
                implicitHeight: 28
                leftPadding: 12
                rightPadding: 12
                onClicked: card.storeBridge.launchApp(card.activeSource, card.actionId)
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? "#2B1E4D" : "#21163B"
                    border.color: "#4C3580"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#F5F0FF"
                    font.pixelSize: 11
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Button {
                visible: !!card.appData.installed && !card.appData.protected
                text: "Remover"
                enabled: !card.storeBridge.busy
                implicitHeight: 28
                leftPadding: 12
                rightPadding: 12
                onClicked: card.storeBridge.removeApp(card.activeSource, card.actionId)
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? "#5B1E31" : "#3A1523"
                    border.color: "#7F1D3A"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#FECDD3"
                    font.pixelSize: 11
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Button {
                visible: !card.appData.installed && !card.appData.aur_warning
                text: "Instalar"
                enabled: !card.storeBridge.busy
                implicitHeight: 28
                leftPadding: 14
                rightPadding: 14
                onClicked: card.storeBridge.installApp(card.activeSource, card.actionId)
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? "#A855F7" : "#8B5CF6"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#FFFFFF"
                    font.pixelSize: 11
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Button {
                visible: !card.appData.installed && !!card.appData.aur_warning
                text: "Detalhes"
                implicitHeight: 28
                leftPadding: 12
                rightPadding: 12
                onClicked: card.storeBridge.openAppDetail(card.appData)
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? "#92400E" : "#78350F"
                    border.color: "#D97706"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#FEF3C7"
                    font.pixelSize: 11
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
