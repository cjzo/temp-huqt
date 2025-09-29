use crate::types::{OrderBook, Side};
use std::collections::{BTreeMap, HashMap};
use slab::Slab;

struct Order {
    id: u64,
    side: Side,
    size: i64,
    price: i64,
    prev: Option<usize>,
    next: Option<usize>,
}

pub struct OrderBookImpl {
    orders: Slab<Order>,
    buy_levels: BTreeMap<i64, (i64, Option<usize>, Option<usize>)>, // price -> (total_size, head_order_id, tail_order_id)
    sell_levels: BTreeMap<i64, (i64, Option<usize>, Option<usize>)>, // price -> (total_size, head_order_id, tail_order_id)
    id_map: HashMap<u64, usize>,
    vol: i64,
    ntnl_volume: i64,
}

impl OrderBook for OrderBookImpl {
    fn new_book() -> Self {
        Self {
            orders: Slab::new(),
            buy_levels: BTreeMap::new(),
            sell_levels: BTreeMap::new(),
            id_map: HashMap::new(),
            vol: 0,
            ntnl_volume: 0,
        }
    }

    fn add_order(&mut self, id: u64, side: Side, mut size: i64, price: i64) {
        // figure out which book it should go into
        // while there are orders on the opposite side, execute those orders
        // if there is remaining size, add to the appropriate side

        // for each match, fill trade_size = min(incoming.size, resting.size)
        // update volumes: self.vol += trade_size; self.ntnl_volume += trade_size * price
        // reduce both sizes
        // if rest size is 0, remove resting order from book (linked list + level update)
        // if fully filled, stop

        // if there is remaining size, insert into the appropriate side's linked list and level map

        // matching + insertion logic

        while size > 0 {
            let best_price_option = match side {
                Side::Bid => self.sell_levels.keys().next().cloned(),
                Side::Ask => self.buy_levels.keys().next_back().cloned(),
            };

            if let Some(best_price) = best_price_option {

                let cross = match side{
                    Side::Bid => price >= best_price,
                    Side::Ask => price <= best_price,
                };

                if !cross {
                    break; // no matches left
                }
                
                // head index of best order LL node
                let head_index = if side == Side::Bid {
                    self.sell_levels.get(&best_price).unwrap().1.unwrap()
                } else {
                    self.buy_levels.get(&best_price).unwrap().1.unwrap()
                };

                let trade_size;
                {
                    let resting = &mut self.orders[head_index];
                    trade_size = size.min(resting.size);
                    resting.size -= trade_size;
                    size -= trade_size;
                }

                self.vol += trade_size;
                self.ntnl_volume += trade_size * best_price;

                if self.orders[head_index].size == 0 {
                    // remove resting order from book
                    let prev = self.orders[head_index].prev;
                    let next = self.orders[head_index].next;

                    let side_map = if self.orders[head_index].side == Side::Bid {
                        &mut self.buy_levels
                    } else {
                        &mut self.sell_levels
                    };

                    if let Some(entry) = side_map.get_mut(&best_price) {
                        entry.0 -= trade_size;

                        if let Some(prev_idx) = prev {
                            self.orders[prev_idx].next = next;
                        } else {
                            entry.1 = next; // new head
                        }

                        if let Some(next_idx) = next {
                            self.orders[next_idx].prev = prev;
                        } else {
                            entry.2 = prev; // new tail
                        }

                        if entry.0 == 0 {
                            side_map.remove(&best_price);
                        }
                    }

                    self.id_map.remove(&self.orders[head_index].id);
                    self.orders.remove(head_index);


                // if level empty, remove level
                } else {
                    let side_map = if self.orders[head_index].side == Side::Bid {
                        &mut self.buy_levels
                    } else {
                        &mut self.sell_levels
                    };
                    let (total, _head, _tail) = side_map.get_mut(&best_price).unwrap();
                    *total -= trade_size;
                } 

            } else {
                break;
            }

        }
        if size > 0 {
            let idx = self.orders.insert(Order {
                id,
                side,
                size,
                price,
                prev: None,
                next: None,
            });
            self.id_map.insert(id, idx);

            let side_map = if side == Side::Bid {
                &mut self.buy_levels
            } else {
                &mut self.sell_levels
            };
            if let Some((total, _head, tail)) = side_map.get_mut(&price) {
                // append to tail
                let current_tail = tail.unwrap();
                self.orders[current_tail].next = Some(idx);
                self.orders[idx].prev = Some(current_tail);
                *total += size;
                *tail = Some(idx);
            } else {
                side_map.insert(price, (size, Some(idx), Some(idx)));
            }
        }

    }

    fn cancel_order(&mut self, id: u64) {
        // unlink + remove logic
        // look up order by id, if not found, return

        // remove from linked list at that price
        // fix prev/next
        // if head changes, update level map
        // if level empty, remove level
        // remove from id_map and orders slab
        if let Some(&idx) = self.id_map.get(&id) {
            let price = self.orders[idx].price;
            let side = self.orders[idx].side;
            let prev = self.orders[idx].prev;
            let next = self.orders[idx].next;
            let size = self.orders[idx].size;

            // choose side map
            let side_map = if side == Side::Bid {
                &mut self.buy_levels
            } else {
                &mut self.sell_levels
            };

            if let Some(entry) = side_map.get_mut(&price) {
                entry.0 -= size; // reduce total size

                // fix prev/next
                if let Some(p) = prev {
                    self.orders[p].next = next;
                } else {
                    entry.1 = next; // update head
                }
                if let Some(n) = next {
                    self.orders[n].prev = prev;
                } else {
                    entry.2 = prev; // update tail
                }

                if entry.0 <= 0 {
                    side_map.remove(&price);
                }
            }

            self.id_map.remove(&id);
            self.orders.remove(idx);
        }
    }

    fn get_vol(&self) -> i64 {
        self.vol
    }

    fn get_ntnl_vol(&self) -> i64 {
        self.ntnl_volume
    }
}
