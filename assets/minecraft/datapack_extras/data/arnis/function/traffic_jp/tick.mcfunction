scoreboard players set #jp_same arnis 0
execute if score #jp_a arnis = #tl_a arnis if score #jp_b arnis = #tl_b arnis if score #jp_pa arnis = #tl_pa arnis if score #jp_pb arnis = #tl_pb arnis run scoreboard players set #jp_same arnis 1
execute if score #jp_same arnis matches 0 run function arnis:traffic_jp/changed
# A lamp that was out of view at a change has an older number, and catches up here.
execute as @e[type=block_display,tag=arnis.jp_lamp] unless score @s arnis.jp = #jp_epoch arnis run function arnis:traffic_jp/show
