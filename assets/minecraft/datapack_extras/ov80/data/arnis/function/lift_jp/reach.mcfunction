# There, for the server. The screens still have a few ticks to go.
scoreboard players operation #l_y arnis = #l_goal arnis
function arnis:lift_jp/put
scoreboard players set @s arnis.lift_s 4
execute if score @s arnis.lift_d matches 1 run scoreboard players set @s arnis.lift_t 7
execute if score @s arnis.lift_d matches -1 run scoreboard players set @s arnis.lift_t 10
