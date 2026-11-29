# Trading Plugin Usage Guide

## Overview

The OpenBot Trading Plugin provides a comprehensive suite of tools for cryptocurrency trading automation with multiple exchange support, built-in strategies, backtesting, and risk management.

## Quick Start

### 1. Configuration

Create `openbot.toml` in your project root:

```toml
[server]
port = 3000
transport = "stdio"

[plugins.code]
enabled = true
workspace_path = "."

[plugins.trading]
enabled = true
paper_trading = true  # Start with paper trading!
default_exchange = "binance"

[plugins.trading.exchanges.binance]
testnet = true
rate_limit = 10
# api_key = ""  # Set via environment variable
# api_secret = ""  # Set via environment variable
```

### 2. Environment Variables (Secure API Keys)

```bash
export OPENBOT_PLUGINS__TRADING__EXCHANGES__BINANCE__API_KEY="your_api_key"
export OPENBOT_PLUGINS__TRADING__EXCHANGES__BINANCE__API_SECRET="your_api_secret"
```

### 3. Run OpenBot

```bash
cd openbot-mcp
cargo build --release
./target/release/openbot
```

## Available Tools

All tools are prefixed with `trading__` and accessible via MCP.

### Get Balance
```json
{
  "name": "trading__get_balance",
  "arguments": {
    "exchange": "binance",
    "asset": "USDT"
  }
}
```

### Place Order (Paper Trading)
```json
{
  "name": "trading__place_order",
  "arguments": {
    "exchange": "binance",
    "symbol": "BTC/USDT",
    "side": "buy",
    "order_type": "limit",
    "quantity": "0.001",
    "price": "50000",
    "time_in_force": "gtc"
  }
}
```

### Get Market Data
```json
{
  "name": "trading__get_market_data",
  "arguments": {
    "exchange": "binance",
    "symbol": "BTC/USDT",
    "data_type": "ticker"
  }
}
```

### Run Strategy
```json
{
  "name": "trading__run_strategy",
  "arguments": {
    "strategy_name": "sma_crossover",
    "exchange": "binance",
    "symbol": "BTC/USDT",
    "parameters": {
      "fast_period": 10,
      "slow_period": 30
    },
    "paper_trading": true
  }
}
```

### Backtest Strategy
```json
{
  "name": "trading__backtest",
  "arguments": {
    "strategy_name": "rsi_mean_reversion",
    "exchange": "binance",
    "symbol": "BTC/USDT",
    "start_date": "2024-01-01T00:00:00Z",
    "end_date": "2024-12-31T23:59:59Z",
    "initial_capital": "10000",
    "parameters": {
      "period": 14,
      "oversold": "30",
      "overbought": "70"
    },
    "interval": "1h"
  }
}
```

### Set Risk Limits
```json
{
  "name": "trading__set_risk_limits",
  "arguments": {
    "exchange": "binance",
    "limits": {
      "max_position_size_usd": "1000",
      "max_position_size_pct": "10",
      "max_daily_loss_usd": "500",
      "max_daily_loss_pct": "5",
      "max_open_orders": 10,
      "max_leverage": 1,
      "allowed_symbols": ["BTC/USDT", "ETH/USDT"],
      "blocked_symbols": []
    }
  }
}
```

## Built-in Strategies

### 1. SMA Crossover (`sma_crossover`)
- **Parameters**: `fast_period` (default: 10), `slow_period` (default: 30)
- **Logic**: Buy when fast SMA crosses above slow SMA, sell when crosses below

### 2. RSI Mean Reversion (`rsi_mean_reversion`)
- **Parameters**: `period` (default: 14), `oversold` (default: 30), `overbought` (default: 70)
- **Logic**: Buy when RSI < oversold, sell when RSI > overbought

### 3. Bollinger Bands (`bollinger_bands`)
- **Parameters**: `period` (default: 20), `std_dev` (default: 2)
- **Logic**: Buy at lower band, sell at upper band, exit at middle band

### 4. MACD (`macd`)
- **Parameters**: `fast_period` (default: 12), `slow_period` (default: 26), `signal_period` (default: 9)
- **Logic**: Buy on MACD crossover above signal, sell on crossover below

## Paper Trading vs Live Trading

**Paper Trading (Default, Safe)**
- No real money at risk
- Simulated order execution
- Perfect for strategy development and testing
- Enabled by default: `paper_trading = true`

**Live Trading**
- Real orders on exchange
- Requires valid API credentials
- **USE WITH EXTREME CAUTION**
- Enable only after thorough testing: `paper_trading = false`

## Risk Management

The plugin includes configurable risk limits:

| Limit | Description |
|-------|-------------|
| `max_position_size_usd` | Maximum position size in USD |
| `max_position_size_pct` | Maximum position as % of portfolio |
| `max_daily_loss_usd` | Maximum daily loss in USD |
| `max_daily_loss_pct` | Maximum daily loss as % |
| `max_open_orders` | Maximum concurrent open orders |
| `max_leverage` | Maximum allowed leverage |
| `allowed_symbols` | Whitelist of tradable symbols |
| `blocked_symbols` | Blacklist of blocked symbols |

## Supported Exchanges

| Exchange | Testnet | Spot | Futures | WebSocket |
|----------|---------|------|---------|-----------|
| Binance | ✅ | ✅ | ✅ | Planned |
| Coinbase | ✅ | ✅ | ❌ | Planned |
| Kraken | ✅ | ✅ | ✅ | Planned |
| Alpaca | ✅ | ✅ | ❌ | Planned |

## Security Best Practices

1. **Always use paper trading first** - Never skip this step
2. **Use environment variables for API keys** - Never commit keys to config files
3. **Enable testnet/sandbox mode** - Use exchange testnets for development
4. **Set risk limits** - Configure before live trading
5. **Monitor positions** - Regularly check `trading__get_positions`
6. **Start small** - Begin with minimal position sizes
7. **Keep API keys secure** - Use read-only keys where possible

## Example Workflow

```bash
# 1. Check market data
trading__get_market_data { "symbol": "BTC/USDT", "data_type": "ticker" }

# 2. Run strategy to get signal
trading__run_strategy { "strategy_name": "sma_crossover", "symbol": "BTC/USDT" }

# 3. Check balance
trading__get_balance { "exchange": "binance" }

# 4. Place paper trade
trading__place_order { "symbol": "BTC/USDT", "side": "buy", "order_type": "market", "quantity": "0.001" }

# 5. Check positions
trading__get_positions { "exchange": "binance" }

# 6. Backtest strategy
trading__backtest { "strategy_name": "rsi_mean_reversion", "symbol": "BTC/USDT", "start_date": "2024-01-01", "end_date": "2024-12-31", "initial_capital": "10000" }
```

## Troubleshooting

### "Exchange not configured"
- Ensure the exchange is defined in config
- Check `default_exchange` is set

### "Invalid API credentials"
- Verify API key/secret are correct
- Ensure testnet keys for testnet, live keys for live
- Check IP whitelist on exchange

### "Rate limit exceeded"
- Reduce request frequency
- Increase `rate_limit` in config
- Use WebSocket for real-time data (planned)

### "Insufficient balance"
- Check `trading__get_balance`
- Ensure enough quote currency (USDT) for buys
- Ensure enough base currency (BTC) for sells

## Extending the Plugin

To add a new strategy:
1. Create a new struct implementing the `Strategy` trait in `strategies.rs`
2. Add it to `create_strategy()` factory function
3. Add the strategy name to the tool's input schema enum

To add a new exchange:
1. Add the exchange to the `Exchange` enum in `models.rs`
2. Implement API endpoints in `client.rs`
3. Add balance/order parsing in `tools.rs`
4. Update config schema in `lib.rs`

## Tags

#openbot #trading #crypto #bot #strategy #backtest #paper-trading #binance #coinbase #kraken #alpaca