(() => {
    const desktop = matchMedia('screen and (min-width:901px)');
    const menuLabel = {zh:'功能選單', en:'Navigation menu', es:'Menú de navegación', vi:'Menu điều hướng'};
    const panes = () => [document.querySelector('#app > .layout > .side'), document.querySelector('#app > .layout > .main')];
    const scope = () => profile ? JSON.stringify([profile.account_code, profile.country_code]) : null;
    let displayedScope = null, displayedView = null;
    function configure([side, main]) {
        if (!side || !main) return;
        for (const pane of [side, main]) {
            if (desktop.matches) pane.tabIndex = 0;
            else pane.removeAttribute('tabindex');
        }
        side.setAttribute('aria-label', menuLabel[primary] || menuLabel.zh);
        main.setAttribute('aria-labelledby', 'local-pane-heading');
        main.querySelector('.page-title h1').id = 'local-pane-heading';
    }
    const previous = render;
    render = function () {
        const currentScope = scope();
        const sameAccount = currentScope !== null && displayedScope === currentScope;
        const sameView = sameAccount && displayedView === view;
        const [side, main] = panes();
        const menuTop = sameAccount ? side?.scrollTop || 0 : 0;
        const position = sameView ? [main?.scrollLeft || 0, main?.scrollTop || 0] : [0, 0];
        const active = document.activeElement;
        const refocus = sameAccount && active === side ? 0 : sameView && active === main ? 1 : null;
        previous();
        displayedScope = currentScope;
        displayedView = view;
        const next = panes();
        configure(next);
        if (desktop.matches) {
            // Restore at final column widths rather than at the grid's default width.
            window.mountLocalSidebarWidth?.();
            if (refocus !== null) next[refocus]?.focus({preventScroll:true});
            next[0]?.scrollTo(0, menuTop);
            next[1]?.scrollTo(...position);
        }
    };
    desktop.addEventListener('change', () => configure(panes()));
})();
