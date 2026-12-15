# Skinner

Скины для интерфейса Steam Deck. Skinner работает в фоне, сам ставит темы
и сам обновляется. Включать и выключать темы можно в меню быстрого доступа,
на вкладке Skinner.

## Установка

1. Переключи Деку в режим рабочего стола.
2. Скачай [Install Skinner.desktop](https://github.com/protocolXlll/skinner/releases/latest/download/Install%20Skinner.desktop).
3. Запусти его двойным кликом. Откроется окно терминала, дождись надписи
   «Skinner is installed».
4. Вернись в игровой режим. Тема появится через несколько секунд.

## Обновления

Раз в час Skinner проверяет новые версии себя и тем и ставит их сам.

## Удаление

В режиме рабочего стола открой Konsole и выполни:

```sh
curl -fsSL https://github.com/protocolXlll/skinner/releases/latest/download/uninstall.sh | bash
```
