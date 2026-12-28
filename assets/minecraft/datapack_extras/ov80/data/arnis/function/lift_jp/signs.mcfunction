# "▲ 2" over the doors and in the car. Uses the car's floor and direction.
execute as @e[type=marker,tag=arnis.lift_floor] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f = #l_f arnis run data modify storage arnis:lift label set from entity @s data.label
data modify storage arnis:lift arrow set value "　"
execute if score @s arnis.lift_s matches 3 if score @s arnis.lift_d matches 1 run data modify storage arnis:lift arrow set value "▲"
execute if score @s arnis.lift_s matches 3 if score @s arnis.lift_d matches -1 run data modify storage arnis:lift arrow set value "▼"
execute as @e[type=text_display,tag=arnis.lift_sign] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/sign with storage arnis:lift
