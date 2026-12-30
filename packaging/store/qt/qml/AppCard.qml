import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Bazaar + Big Sur Purple application card (zero fake window chrome, native SF Pro Rounded)
Rectangle {
    id: card

    required property var appData
    required property var storeBridge
    property bool compact: false

    radius: 14
    color: hoverArea.hovered ? "#1B1330" : "#130D21"
    border.color: hoverArea.hovered ? "#8B5CF6" : "#2A1E47"
    border.width: 1
    implicitHeight: compact ? 132 : 148

    Behavior on color { ColorAnimation { duration: 120 } }
    Behavior on border.color { ColorAnimation { duration: 120 } }

    HoverHandler { id: hoverArea }

    readonly property string activeSource: appData.installed && appData.installed_source
        ? appData.installed_source
        : (appData.primary_source || "flatpak")

    readonly property string actionId: activeSource === "flatpak"
        ? (appData.flatpak_id || appData.pacman_pkg || appData.id)
        : (appData.pacman_pkg || appData.flatpak_id || appData.id)

    function badgeColor(badge) {
        if (badge === "Flatpak") return "#3B2870"
        if (badge === "CachyOS") return "#1D4D4F"
        if (badge === "Lottus") return "#581C87"
        return "#1E3A5F"
    }

    function badgeTextColor(badge) {
        if (badge === "Flatpak") return "#DDD6FE"
        if (badge === "CachyOS") return "#99F6E4"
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

            Rectangle {
                width: 42
                height: 42
                radius: 11
                color: "#21153B"
                border.color: "#3F2B6B"
                border.width: 1

                Text {
                    anchors.centerIn: parent
                    text: (appData.name || "A").slice(0, 1).toUpperCase()
                    color: "#C4B5FD"
                    font.pixelSize: 18
                    font.bold: true
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Text {
                        text: appData.name || ""
                        color: "#F5F0FF"
                        font.pixelSize: 14
                        font.bold: true
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Rectangle {
                        radius: 6
                        color: card.badgeColor(appData.source_badge || "Flatpak")
                        implicitWidth: badgeLabel.implicitWidth + 12
                        implicitHeight: 20

                        Text {
                            id: badgeLabel
                            anchors.centerIn: parent
                            text: appData.source_badge || "Flatpak"
                            color: card.badgeTextColor(appData.source_badge || "Flatpak")
                            font.pixelSize: 10
                            font.bold: true
                        }
                    }
                }

                Text {
                    text: appData.developer || ""
                    color: "#9B8AC4"
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
        }

        Text {
            text: appData.summary || ""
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
                visible: !!appData.permissions_summary
                text: appData.permissions_summary || ""
                color: "#A78BFA"
                font.pixelSize: 10
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Item {
                visible: !appData.permissions_summary
                Layout.fillWidth: true
            }

            Button {
                visible: !!appData.installed
                text: "Abrir"
                enabled: !storeBridge.busy
                implicitHeight: 28
                leftPadding: 12
                rightPadding: 12
                onClicked: storeBridge.launchApp(card.activeSource, card.actionId)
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
                visible: !!appData.installed && !appData.protected
                text: "Remover"
                enabled: !storeBridge.busy
                implicitHeight: 28
                leftPadding: 12
                rightPadding: 12
                onClicked: storeBridge.removeApp(card.activeSource, card.actionId)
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
                visible: !appData.installed
                text: "Instalar"
                enabled: !storeBridge.busy
                implicitHeight: 28
                leftPadding: 14
                rightPadding: 14
                onClicked: storeBridge.installApp(card.activeSource, card.actionId)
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
        }
    }
}
