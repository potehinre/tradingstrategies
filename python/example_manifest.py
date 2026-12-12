"""Example of a private strategy manifest.

Copy this file to your strategy repository as ``manifest.py`` and point the
backtester at it::

    python -m backtest serve --strategies-dir /path/to/my-strategies
    BACKTEST_STRATEGIES=/path/to/my-strategies python -m backtest run ...

A manifest exposes one ``STRATEGY`` or a ``STRATEGIES`` list.  Each
``StrategySpec`` carries the id, the display label, the strategy class and the
editable inputs (see :mod:`backtest.strategy`).
"""

from __future__ import annotations

from backtest.strategy import StrategySpec

# from my_strategies.trend import MyTrend
# from backtest.strategy import ParamSpec
#
# STRATEGIES = [
#     StrategySpec(
#         id="my_trend",
#         label="My Trend",
#         cls=MyTrend,
#         params=(ParamSpec("length", "Длина", "int", 20, 1, 200, 1),),
#         default_vwap_offset_hours=2,
#         default_htf_anchor_minutes=60,
#     ),
# ]

STRATEGIES: list[StrategySpec] = []
