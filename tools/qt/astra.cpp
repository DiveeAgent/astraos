// The look of programs made with Qt. The desktop writes the colours and the
// shapes (sysboard/src/kin.rs); this hands them to Qt and follows when they
// change. Only what Qt offers to everybody is used, so it works with every 5 and 6.
#include <QApplication>
#include <QDir>
#include <QFile>
#include <QFileSystemWatcher>
#include <QFont>
#include <QIcon>
#include <QMenu>
#include <QMetaObject>
#include <QPalette>
#include <QProxyStyle>
#include <QRegularExpression>
#include <QStyleFactory>
#include <QStylePlugin>
#include <QTimer>

static QString file() { return QDir::homePath() + "/.config/astra/qt.qss"; }

class Astra : public QProxyStyle {
public:
    Astra() : QProxyStyle(QStyleFactory::create("Fusion")) { read(); }
    QPalette standardPalette() const override { return pal; }
    using QProxyStyle::polish;
    void polish(QPalette &p) override { p = pal; }
    void polish(QApplication *a) override {
        QProxyStyle::polish(a); if (on) return; on = true;
        QIcon::setThemeName("Astra"); auto *w = new QFileSystemWatcher({file(), QDir::homePath() + "/.config/astra"}, this);
        QObject::connect(w, &QFileSystemWatcher::directoryChanged, this, [this] { soon(); }); QObject::connect(w, &QFileSystemWatcher::fileChanged, this, [this] { soon(); });
        // (not from in here: Qt is in the middle of taking this style, and it may take another
        // one right after: then nothing of this one may be left)
        QTimer::singleShot(0, this, [this] { wear(); });
    }
    void polish(QWidget *w) override {
        QProxyStyle::polish(w); if (qobject_cast<QMenu *>(w) && !w->testAttribute(Qt::WA_TranslucentBackground)) w->setAttribute(Qt::WA_TranslucentBackground, true);
    }
    int pixelMetric(PixelMetric m, const QStyleOption *o, const QWidget *w) const override {
        switch (m) { case PM_LayoutLeftMargin: case PM_LayoutRightMargin: case PM_LayoutTopMargin: case PM_LayoutBottomMargin: return 12; case PM_LayoutHorizontalSpacing: case PM_LayoutVerticalSpacing: return 8; case PM_SmallIconSize: return 18; default: return QProxyStyle::pixelMetric(m, o, w); }
    }
    int styleHint(StyleHint h, const QStyleOption *o, const QWidget *w, QStyleHintReturn *r) const override {
        switch (h) { case SH_DialogButtonBox_ButtonsHaveIcons: return 0; case SH_ItemView_ShowDecorationSelected: return 1; case SH_ComboBox_Popup: return 0; case SH_EtchDisabledText: return 0; default: return QProxyStyle::styleHint(h, o, w, r); }
    }
private:
    QPalette pal; QString sheet, worn; bool on = false, waits = false;
    void soon() { if (waits) return; waits = true; QTimer::singleShot(250, this, [this] { waits = false; const QString was = sheet; read(); if (sheet != was) wear(); }); }
    void wear() { QFont f = qApp->font(); f.setFamily("Inter"); f.setPointSizeF(10); qApp->setFont(f); qApp->setPalette(pal); const QString now = qApp->styleSheet(); if (now.isEmpty() || now == worn) { worn = sheet; qApp->setStyleSheet(sheet); } }
    void read() {
        QFile f(file()); if (!f.open(QIODevice::ReadOnly)) { pal = QProxyStyle::standardPalette(); return; } sheet = QString::fromUtf8(f.readAll());
        auto c = [this](const char *n, const char *d) { const auto m = QRegularExpression(QString("\\b%1=(#[0-9a-fA-F]{6,8})").arg(n)).match(sheet); return QColor(m.hasMatch() ? m.captured(1) : QString(d)); };
        const QColor win = c("win", "#1b1b1e"), view = c("view", "#1f1f22"), side = c("side", "#212124"), text = c("text", "#f5f5f7"), dim = c("dim", "#909096"), soft = c("soft", "#303033"), accent = c("accent", "#ff0084"), ink = c("ink", "#ffffff"), menu = c("menu", "#2a2a2d");
        QPalette p(text, soft, soft.lighter(115), win.darker(140), soft, text, QColor(Qt::white), view, win);
        p.setColor(QPalette::AlternateBase, side); p.setColor(QPalette::ToolTipBase, menu); p.setColor(QPalette::ToolTipText, text); p.setColor(QPalette::PlaceholderText, dim); p.setColor(QPalette::Highlight, accent); p.setColor(QPalette::HighlightedText, ink); p.setColor(QPalette::Link, accent); p.setColor(QPalette::LinkVisited, accent); p.setColor(QPalette::Mid, soft); p.setColor(QPalette::Shadow, QColor(0, 0, 0, 90));
        for (auto r : {QPalette::WindowText, QPalette::Text, QPalette::ButtonText}) p.setColor(QPalette::Disabled, r, dim);
        pal = p;
    }
};

class Plugin : public QStylePlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QStyleFactoryInterface_iid FILE "astra.json")
public:
    QStyle *create(const QString &k) override { return k.compare("astra", Qt::CaseInsensitive) == 0 ? new Astra : nullptr; }
};
#include "astra.moc"
