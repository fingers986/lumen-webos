(function () {
    'use strict';
    // The package chooses one fixed Lumen action. Launch parameters, the URL
    // and external data are never passed to the existing TV scripts.
    var command;
    if (window.LUMEN_SHORTCUT === 'settings') {
        command = 'sh /var/lib/homehook/gear.sh';
    } else if (window.LUMEN_SHORTCUT === 'home') {
        command = 'sh /var/lib/homehook/home.sh';
    } else {
        window.close();
        return;
    }

    var closed = false;
    var timer = window.setTimeout(close, 3000);
    var bridge;
    function close() {
        if (closed) return;
        closed = true;
        window.clearTimeout(timer);
        window.close();
    }
    try {
        bridge = new window.PalmServiceBridge();
        bridge.onservicecallback = close;
        bridge.call('luna://org.webosbrew.hbchannel.service/exec', JSON.stringify({command: command}));
    } catch (unused) {
        close();
    }
}());
