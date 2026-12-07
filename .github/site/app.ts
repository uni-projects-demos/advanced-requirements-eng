((): void => {
    const translationKeys = [
        'name',
        'title',
        'subtitle',
        'sprint',
        'rate',
        'coverage',
        'scenarios',
        'features',
        'passed',
        'failed',
        'skipped',
        'unknown',
        'lineJacoco',
        'branchJacoco',
        'contributors',
        'projectGroup',
        'contributor',
        'line',
        'branch',
        'total',
        'unattributed',
        'language',
        'searchLanguages',
        'close',
        'github',
        'theme',
        'controls',
        'comparison',
        'unavailable',
        'testCases',
        'testClasses',
    ] as const;

    type TranslationKey = (typeof translationKeys)[number];
    type Locale = Readonly<Partial<Record<TranslationKey, string>>>;
    type Theme = 'light' | 'dark';
    type TranslationAttribute = 'i18n' | 'label' | 'placeholder';
    type StorageKey = 'theme' | 'locale';
    type Dictionary = ReadonlyMap<string, Locale>;

    const defaultLocale = 'en';
    const knownKeys: ReadonlySet<string> = new Set(translationKeys);
    const rtlLanguages: ReadonlySet<string> = new Set(['ar', 'he', 'fa', 'ur', 'sd', 'ps', 'yi']);
    const localeAliases: ReadonlyMap<string, string> = new Map([
        ['iw', 'he'],
        ['in', 'id'],
        ['ji', 'yi'],
        ['tl', 'fil'],
        ['nb', 'no'],
        ['nn', 'no'],
    ]);

    const root = document.documentElement;

    function isRecord(value: unknown): value is Record<string, unknown> {
        return typeof value === 'object' && value !== null && !Array.isArray(value);
    }

    function isTranslationKey(key: string): key is TranslationKey {
        return knownKeys.has(key);
    }

    function parseLocales(source: string): Dictionary {
        const dictionary = new Map<string, Locale>();
        let payload: unknown;

        try {
            payload = JSON.parse(source);
        } catch {
            return dictionary;
        }

        if (!isRecord(payload)) {
            return dictionary;
        }

        for (const [code, candidate] of Object.entries(payload)) {
            if (
                !/^[a-z]{2,3}(?:-[a-zA-Z0-9]{2,8})*$/.test(code) ||
                !isRecord(candidate)
            ) {
                continue;
            }

            const locale: Partial<Record<TranslationKey, string>> = {};

            for (const [key, value] of Object.entries(candidate)) {
                if (isTranslationKey(key) && typeof value === 'string') {
                    locale[key] = value;
                }
            }

            dictionary.set(code, locale);
        }

        return dictionary;
    }

    const dictionary = parseLocales(
        document.getElementById('locales')?.textContent ?? '{}',
    );

    const storage = {
        get(key: StorageKey): string | null {
            try {
                return localStorage.getItem(`bdd-${key}`);
            } catch {
                return null;
            }
        },
        set(key: StorageKey, value: string): void {
            try {
                localStorage.setItem(`bdd-${key}`, value);
            } catch {}
        },
    };

    function eachElement(selector: string, visit: (element: HTMLElement) => void): void {
        document.querySelectorAll(selector).forEach((element): void => {
            if (element instanceof HTMLElement) {
                visit(element);
            }
        });
    }

    function dialog(id: string): HTMLDialogElement | null {
        const element = document.getElementById(id);
        return element instanceof HTMLDialogElement ? element : null;
    }

    function initialiseTheme(): void {
        const media = matchMedia('(prefers-color-scheme: dark)');
        const stored = storage.get('theme');
        let preferred: Theme | null = stored === 'light' || stored === 'dark' ? stored : null;
        const button = document.getElementById('theme');

        function update(): void {
            const theme = preferred ?? (media.matches ? 'dark' : 'light');
            root.dataset['theme'] = theme;
            button?.setAttribute('aria-pressed', String(theme === 'dark'));
        }

        update();
        media.addEventListener('change', update);
        button?.addEventListener('click', (): void => {
            preferred = root.dataset['theme'] === 'dark' ? 'light' : 'dark';
            storage.set('theme', preferred);
            update();
        });
    }

    function resolveLocale(code: string): string {
        const normalized = code.toLowerCase();
        const exact = Array.from(dictionary.keys()).find(
            (candidate) => candidate.toLowerCase() === normalized,
        );

        if (exact !== undefined) {
            return exact;
        }

        if (/^zh-(hant|hk|mo)(-|$)/.test(normalized)) {
            return 'zh-TW';
        }

        const base = normalized.split('-')[0] ?? defaultLocale;

        return localeAliases.get(base) ?? base;
    }

    function translateElements(
        words: Locale,
        attribute: TranslationAttribute,
        apply: (element: HTMLElement, word: string) => void,
    ): void {
        eachElement(`[data-${attribute}]`, (element): void => {
            const key = element.dataset[attribute];
            const word = key !== undefined && isTranslationKey(key) ? words[key] : undefined;

            if (word) {
                apply(element, word);
            }
        });
    }

    function languageNames(locale: string): Intl.DisplayNames | undefined {
        try {
            if (Intl.DisplayNames.supportedLocalesOf([locale]).length > 0) {
                return new Intl.DisplayNames([locale], { type: 'language', fallback: 'none' });
            }
        } catch {}

        return undefined;
    }

    function languageName(names: Intl.DisplayNames | undefined, code: string): string | undefined {
        const tag = code === 'zh' ? 'zh-Hans' : code === 'zh-TW' ? 'zh-Hant' : code;

        try {
            return names?.of(tag);
        } catch {
            return undefined;
        }
    }

    const englishNames = languageNames(defaultLocale);
    const searchElement = document.getElementById('locale-search');
    const searchInput = searchElement instanceof HTMLInputElement ? searchElement : null;
    const localeOptions = document.getElementById('locale-options');
    const localeDialog = dialog('locale');

    function searchKey(value: string): string {
        return value.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase();
    }

    function filterLocales(): void {
        const query = searchKey(searchInput?.value.trim() ?? '');

        eachElement('[data-locale]', (button): void => {
            const code = button.dataset['locale'] ?? '';

            const terms = [
                code,
                button.querySelector('.locale-name')?.textContent ?? '',
                dictionary.get(code)?.name ?? '',
                languageName(englishNames, code) ?? '',
            ];

            button.hidden = !terms.some((term) => searchKey(term).includes(query));
        });

        if (localeOptions) {
            localeOptions.scrollTop = 0;
        }
    }

    function resetLocaleSearch(): void {
        if (searchInput) {
            searchInput.value = '';
        }

        filterLocales();
    }

    function applyLocale(code: string): void {
        const selected = dictionary.has(code) ? code : defaultLocale;
        const words: Locale = { ...dictionary.get(defaultLocale), ...dictionary.get(selected) };

        root.lang = selected;
        root.dir = rtlLanguages.has(selected.split('-')[0] ?? selected) ? 'rtl' : 'ltr';

        translateElements(words, 'i18n', (element, word): void => {
            element.textContent = word;
        });

        translateElements(words, 'label', (element, word): void => {
            element.setAttribute('aria-label', word);

            if (element.matches('button, a, span')) {
                element.title = word;
            }
        });

        translateElements(words, 'placeholder', (element, word): void => {
            if (element instanceof HTMLInputElement) {
                element.placeholder = word;
            }
        });

        const names = languageNames(selected);
        const displayLocale = names?.resolvedOptions().locale ?? selected;

        eachElement('[data-locale]', (element): void => {
            const code = element.dataset['locale'] ?? defaultLocale;
            const name = element.querySelector('.locale-name');
            const translated = languageName(names, code);

            element.setAttribute('aria-pressed', String(code === selected));

            if (name instanceof HTMLElement) {
                name.textContent = translated ?? dictionary.get(code)?.name ?? code;
                name.lang = translated ? displayLocale : code;
            }
        });

        filterLocales();

        storage.set('locale', selected);
    }

    function initialiseLocale(): void {
        const initial = storage.get('locale');
        const languages = navigator.languages || [navigator.language];
        const preferred =
            initial && dictionary.has(initial)
                ? initial
                : languages
                    .map(resolveLocale)
                    .find((code) => dictionary.has(code)) ?? defaultLocale;

        applyLocale(preferred);
        searchInput?.addEventListener('input', filterLocales);
        localeDialog?.addEventListener('close', resetLocaleSearch);

        eachElement('[data-locale]', (button): void => {
            button.addEventListener('click', (): void => {
                applyLocale(button.dataset['locale'] ?? defaultLocale);
                localeDialog?.close();
            });
        });
    }

    function initialiseDialogs(): void {
        eachElement('[data-dialog]', (button): void => {
            button.addEventListener('click', (): void => {
                const target = dialog(button.dataset['dialog'] ?? '');

                if (!target || target.open) {
                    return;
                }

                const isLocaleDialog = target === localeDialog;

                if (isLocaleDialog) {
                    resetLocaleSearch();
                }

                target.showModal();

                if (isLocaleDialog) {
                    searchInput?.focus();
                }
            });
        });

        document.querySelectorAll('dialog').forEach((element): void => {
            element.addEventListener('click', (event: MouseEvent): void => {
                if (event.target !== element) {
                    return;
                }

                const bounds = element.getBoundingClientRect();
                if (
                    event.clientX < bounds.left ||
                    event.clientX > bounds.right ||
                    event.clientY < bounds.top ||
                    event.clientY > bounds.bottom
                ) {
                    element.close();
                }
            });
        });
    }

    function initialiseActions(): void {
        eachElement('.actions', (actions): void => {
            const first = actions.firstElementChild;
            const last = actions.lastElementChild;

            if (!first || !last) {
                return;
            }

            const update = (): void => {
                actions.classList.toggle(
                    'wrapped',
                    first.getBoundingClientRect().bottom <= last.getBoundingClientRect().top,
                );
            };

            const observer = new ResizeObserver(update);
            observer.observe(actions);
            for (const action of Array.from(actions.children)) {
                observer.observe(action, { box: 'border-box' });
            }
            update();
        });
    }

    initialiseTheme();
    initialiseLocale();
    initialiseDialogs();
    initialiseActions();
})();
